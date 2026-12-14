import { FolderIntake, type PhotoFileEntry } from '../FolderIntake';
import type { PhotoLoaderService } from '../services/PhotoLoaderService';
import { ThumbnailCacheStore } from '../ThumbnailCacheStore';
import {
  decodeExifOrientation,
  readExifOrientationFromBlob,
} from '../utils/exifReader';
import { formatCameraDisplayName } from '../utils/metadataHeader';
import type { CollectionMembership, WasmBridge } from '../WasmBridge';

export interface CameraCountEntry {
  cameraName: string;
  count: number;
}

export interface DiscoveredPhotoMetadata {
  cameraMake?: string;
  cameraModel?: string;
  lensModel?: string;
  focalLength?: number;
  takenTime?: number;
  rating?: number;
  status?: string;
  keywords?: string[];
  collections?: CollectionMembership[];
  hasEdits?: boolean;
}

export interface FilmstripDelegate {
  onSelectPhoto: (
    idx: number,
    centerFilmstrip: boolean,
    keepMultiSelection: boolean,
  ) => void;
  onClearSelection?: () => void;
  onFilterStateChanged?: (
    visibleCount: number,
    totalCount: number,
    cameraCounts: CameraCountEntry[],
  ) => void;
  onThumbnailReady?: (idx: number, previewUrl: string) => void;
  onPhotoMetadataDiscovered?: (
    idx: number,
    info: DiscoveredPhotoMetadata,
  ) => void;
}

export class FilmstripController {
  private container: HTMLElement;
  private countBadge: HTMLElement | null;
  private emptyState: HTMLElement | null;
  private bridge: WasmBridge;
  private loaderService: PhotoLoaderService;
  private delegate: FilmstripDelegate;

  private fileEntries: PhotoFileEntry[] = [];
  private activeIdx: number = -1;
  private selectedIndices: Set<number> = new Set();
  private cardRotations: Map<
    number,
    { rotation: number; flipH: boolean; flipV: boolean }
  > = new Map();
  private thumbCache: Map<number, string> = new Map(); // idx -> Blob URL
  private thumbLoadingSet: Set<number> = new Set();
  private entryCameraNames: Map<number, string> = new Map();
  private rawOnlyFilter: boolean = false;
  private cameraFilter: string | null = null;
  private visibleIndices: number[] = [];

  private observer: IntersectionObserver | null = null;
  private thumbnailQueue: number[] = [];
  private activeDecodes: number = 0;
  private loadGeneration: number = 0;
  private static readonly MAX_CONCURRENT_THUMBNAILS = 3;

  constructor(
    container: HTMLElement,
    countBadge: HTMLElement | null,
    emptyState: HTMLElement | null,
    bridge: WasmBridge,
    loaderService: PhotoLoaderService,
    delegate: FilmstripDelegate,
  ) {
    this.container = container;
    this.countBadge = countBadge;
    this.emptyState = emptyState;
    this.bridge = bridge;
    this.loaderService = loaderService;
    this.delegate = delegate;

    this.initObserver();
  }

  private initObserver() {
    if ('IntersectionObserver' in window) {
      this.observer = new IntersectionObserver(
        (entries) => {
          for (const entry of entries) {
            const idxStr = entry.target.getAttribute('data-idx');
            if (idxStr !== null) {
              const idx = parseInt(idxStr, 10);
              if (entry.isIntersecting) {
                this.enqueueThumbnail(idx);
              } else {
                this.cancelThumbnail(idx);
              }
            }
          }
        },
        {
          root: this.container,
          rootMargin: '150px',
          threshold: 0.01,
        },
      );
    }
  }

  public getEntries(): PhotoFileEntry[] {
    return this.fileEntries;
  }

  public getActiveIndex(): number {
    return this.activeIdx;
  }

  public getActiveEntry(): PhotoFileEntry | null {
    if (this.activeIdx >= 0 && this.activeIdx < this.fileEntries.length) {
      return this.fileEntries[this.activeIdx];
    }
    return null;
  }

  public getSelectedPhotos(): PhotoFileEntry[] {
    const visibleSet = new Set(this.visibleIndices);
    if (this.selectedIndices.size > 1) {
      const sorted = Array.from(this.selectedIndices)
        .filter((i) => visibleSet.has(i))
        .sort((a, b) => a - b);
      return sorted.map((i) => this.fileEntries[i]).filter(Boolean);
    }
    if (
      this.activeIdx >= 0 &&
      this.activeIdx < this.fileEntries.length &&
      visibleSet.has(this.activeIdx)
    ) {
      return [this.fileEntries[this.activeIdx]];
    }
    return [];
  }

  public getRawOnlyFilter(): boolean {
    return this.rawOnlyFilter;
  }

  public getCameraFilter(): string | null {
    return this.cameraFilter;
  }

  public getVisibleCount(): number {
    return this.visibleIndices.length;
  }

  public getVisibleIndices(): number[] {
    return [...this.visibleIndices];
  }

  public getCameraCounts(): CameraCountEntry[] {
    const counts = new Map<string, number>();
    for (let i = 0; i < this.fileEntries.length; i++) {
      if (
        this.rawOnlyFilter &&
        !FolderIntake.isRawExtension(this.fileEntries[i].name)
      ) {
        continue;
      }
      const camera = this.entryCameraNames.get(i);
      if (camera) {
        counts.set(camera, (counts.get(camera) ?? 0) + 1);
      }
    }

    return Array.from(counts.entries())
      .map(([cameraName, count]) => ({ cameraName, count }))
      .sort((a, b) => {
        if (b.count !== a.count) return b.count - a.count;
        const lowerCmp = a.cameraName
          .toLowerCase()
          .localeCompare(b.cameraName.toLowerCase());
        return lowerCmp !== 0
          ? lowerCmp
          : a.cameraName.localeCompare(b.cameraName);
      });
  }

  public setRawOnlyFilter(rawOnly: boolean): void {
    if (this.rawOnlyFilter === rawOnly) return;
    this.rawOnlyFilter = rawOnly;
    this.applyFilters();
  }

  public setCameraFilter(cameraName: string | null): void {
    const normalized = cameraName?.trim() || null;
    if (this.cameraFilter === normalized) return;
    this.cameraFilter = normalized;
    this.applyFilters();
  }

  public setEntryCameraName(idx: number, cameraName: string | null): void {
    if (idx < 0 || idx >= this.fileEntries.length) return;
    const normalized = cameraName?.trim() || null;
    const prev = this.entryCameraNames.get(idx) ?? null;
    if (prev === normalized) return;
    if (normalized) {
      this.entryCameraNames.set(idx, normalized);
    } else {
      this.entryCameraNames.delete(idx);
    }
    if (this.cameraFilter !== null) {
      this.applyFilters();
    } else {
      this.delegate.onFilterStateChanged?.(
        this.visibleIndices.length,
        this.fileEntries.length,
        this.getCameraCounts(),
      );
    }
  }

  private matchesFilters(idx: number): boolean {
    const entry = this.fileEntries[idx];
    if (!entry) return false;
    if (this.rawOnlyFilter && !FolderIntake.isRawExtension(entry.name)) {
      return false;
    }
    if (this.cameraFilter !== null) {
      const cam = this.entryCameraNames.get(idx);
      if (cam !== this.cameraFilter) {
        return false;
      }
    }
    return true;
  }

  private updateCountBadge(): void {
    if (!this.countBadge) return;
    const total = this.fileEntries.length;
    if (total === 0) {
      this.countBadge.innerText = '0 Photos Loaded';
      return;
    }
    const visible = this.visibleIndices.length;
    if (this.rawOnlyFilter || this.cameraFilter !== null) {
      this.countBadge.innerText = `${visible} of ${total} Photos`;
    } else {
      this.countBadge.innerText = `${total} ${total === 1 ? 'Photo' : 'Photos'} Loaded`;
    }
  }

  private applyFilters(emitSelectionOnHide: boolean = true): void {
    const nextVisible: number[] = [];
    for (let i = 0; i < this.fileEntries.length; i++) {
      const visible = this.matchesFilters(i);
      if (visible) {
        nextVisible.push(i);
      }
      const cardEl = document.getElementById(`thumb-card-${i}`);
      if (cardEl) {
        cardEl.classList.toggle('hidden', !visible);
      }
    }
    this.visibleIndices = nextVisible;
    const visibleSet = new Set(nextVisible);

    // Prune hidden entries from multi-selection
    for (const selIdx of Array.from(this.selectedIndices)) {
      if (!visibleSet.has(selIdx)) {
        this.selectedIndices.delete(selIdx);
      }
    }

    // Re-anchor active photo if currently hidden
    if (
      emitSelectionOnHide &&
      this.activeIdx >= 0 &&
      !visibleSet.has(this.activeIdx)
    ) {
      if (nextVisible.length > 0) {
        const fallbackIdx = nextVisible[0];
        this.updateCardSelectionClasses();
        this.delegate.onSelectPhoto(fallbackIdx, true, false);
      } else {
        this.activeIdx = -1;
        this.selectedIndices.clear();
        this.updateCardSelectionClasses();
        this.delegate.onClearSelection?.();
      }
    } else {
      this.updateCardSelectionClasses();
    }

    this.updateCountBadge();
    this.delegate.onFilterStateChanged?.(
      this.visibleIndices.length,
      this.fileEntries.length,
      this.getCameraCounts(),
    );
  }

  public loadPhotos(
    entries: PhotoFileEntry[],
    initialPhotoName?: string | null,
  ) {
    this.loadGeneration++;
    this.fileEntries = entries;
    this.activeIdx = -1;
    this.selectedIndices.clear();
    this.entryCameraNames.clear();
    this.cameraFilter = null;
    this.visibleIndices = entries.map((_, i) => i);
    this.loaderService.clearPrewarmed();

    if (this.emptyState) {
      this.emptyState.classList.add('hidden');
    }

    // Revoke previous session Blob URLs to avoid memory leaks
    for (const [, oldUrl] of this.thumbCache) {
      URL.revokeObjectURL(oldUrl);
    }
    this.thumbCache.clear();
    this.cardRotations.clear();
    this.thumbnailQueue = [];
    this.thumbLoadingSet.clear();

    if (this.observer) {
      this.observer.disconnect();
    }

    // Render Filmstrip Cards via single fragment to avoid N DOM reflows on large shoots
    this.container.innerHTML = '';
    const fragment = document.createDocumentFragment();
    const cards: HTMLElement[] = [];

    entries.forEach((entry, idx) => {
      const card = document.createElement('div');
      card.className = `thumb-card ${idx === 0 ? 'active' : ''}`;
      card.setAttribute('data-idx', `${idx}`);
      card.id = `thumb-card-${idx}`;
      card.tabIndex = 0;
      card.setAttribute('role', 'button');
      card.setAttribute('aria-label', `Select photo ${entry.name}`);
      card.setAttribute('aria-current', idx === 0 ? 'true' : 'false');

      const iconContainer = document.createElement('div');
      iconContainer.className = 'thumb-icon-placeholder';
      iconContainer.innerHTML = `<svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path d="M14.5 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7.5L14.5 2z"/><polyline points="14 2 14 8 20 8"/></svg>`;

      const title = document.createElement('div');
      title.className = 'thumb-title';
      title.innerText = entry.name;

      card.appendChild(iconContainer);
      card.appendChild(title);

      const selectSingle = () => {
        this.selectedIndices.clear();
        this.selectedIndices.add(idx);
        this.updateCardSelectionClasses();
        this.delegate.onSelectPhoto(idx, false, false);
      };

      card.addEventListener('click', (e: MouseEvent) => {
        if (e.metaKey || e.ctrlKey) {
          if (this.selectedIndices.has(idx)) {
            if (this.selectedIndices.size > 1) {
              this.selectedIndices.delete(idx);
            }
          } else {
            this.selectedIndices.add(idx);
          }
          this.updateCardSelectionClasses();
          this.delegate.onSelectPhoto(idx, false, true);
        } else if (e.shiftKey && this.activeIdx >= 0) {
          const start = Math.min(this.activeIdx, idx);
          const end = Math.max(this.activeIdx, idx);
          const visibleSet = new Set(this.visibleIndices);
          this.selectedIndices.clear();
          for (let i = start; i <= end; i++) {
            if (visibleSet.has(i)) {
              this.selectedIndices.add(i);
            }
          }
          this.updateCardSelectionClasses();
          this.delegate.onSelectPhoto(idx, false, true);
        } else {
          selectSingle();
        }
      });

      card.addEventListener('keydown', (e: KeyboardEvent) => {
        if (e.key === 'Enter' || e.key === ' ') {
          e.preventDefault();
          selectSingle();
        }
      });

      fragment.appendChild(card);
      cards.push(card);
    });

    this.container.appendChild(fragment);
    if (this.observer) {
      for (const card of cards) {
        this.observer.observe(card);
      }
    }

    this.applyFilters(false);

    // Select initial visible photo
    if (this.visibleIndices.length > 0) {
      let initialIdx = this.visibleIndices[0];
      if (initialPhotoName) {
        const visibleSet = new Set(this.visibleIndices);
        const found = entries.findIndex(
          (e, i) => visibleSet.has(i) && e.name === initialPhotoName,
        );
        if (found >= 0) initialIdx = found;
      }
      this.selectIndex(initialIdx, true, false);
      this.delegate.onSelectPhoto(initialIdx, true, false);
    } else if (entries.length > 0) {
      this.delegate.onClearSelection?.();
    }
  }

  public selectIndex(
    idx: number,
    centerFilmstrip: boolean = false,
    keepMultiSelection: boolean = false,
  ) {
    if (idx < 0 || idx >= this.fileEntries.length) return;
    this.activeIdx = idx;

    if (!keepMultiSelection) {
      this.selectedIndices.clear();
      this.selectedIndices.add(idx);
    }

    this.updateCardSelectionClasses();

    if (centerFilmstrip) {
      this.centerActiveThumb(true);
    }
  }

  public selectNext(wrap: boolean = false): void {
    if (this.visibleIndices.length === 0) return;
    const pos = this.visibleIndices.indexOf(this.activeIdx);
    let nextPos = pos >= 0 ? pos + 1 : 0;
    if (nextPos >= this.visibleIndices.length) {
      nextPos = wrap ? 0 : this.visibleIndices.length - 1;
    }
    const nextIdx = this.visibleIndices[nextPos];
    if (nextIdx !== undefined && nextIdx !== this.activeIdx) {
      this.delegate.onSelectPhoto(nextIdx, true, false);
    }
  }

  public selectPrevious(wrap: boolean = false): void {
    if (this.visibleIndices.length === 0) return;
    const pos = this.visibleIndices.indexOf(this.activeIdx);
    let prevPos = pos >= 0 ? pos - 1 : 0;
    if (prevPos < 0) {
      prevPos = wrap ? this.visibleIndices.length - 1 : 0;
    }
    const prevIdx = this.visibleIndices[prevPos];
    if (prevIdx !== undefined && prevIdx !== this.activeIdx) {
      this.delegate.onSelectPhoto(prevIdx, true, false);
    }
  }

  public updateCardSelectionClasses() {
    const cards = this.container.querySelectorAll('.thumb-card');
    cards.forEach((c, i) => {
      c.classList.toggle('active', i === this.activeIdx);
      c.classList.toggle('selected', this.selectedIndices.has(i));
      c.setAttribute('aria-current', i === this.activeIdx ? 'true' : 'false');
    });
  }

  public centerActiveThumb(smooth: boolean = true) {
    const cardEl = document.getElementById(`thumb-card-${this.activeIdx}`);
    if (cardEl && this.container) {
      const containerWidth = this.container.clientWidth;
      const cardOffsetLeft = cardEl.offsetLeft;
      const cardWidth = cardEl.offsetWidth;
      const targetScrollLeft =
        cardOffsetLeft - containerWidth / 2 + cardWidth / 2;

      this.container.scrollTo({
        left: Math.max(0, targetScrollLeft),
        behavior: smooth ? 'smooth' : 'auto',
      });
    }
  }

  public updateThumbnailCardOrientation(
    idx: number,
    rotation: number = 0,
    flipH: boolean = false,
    flipV: boolean = false,
  ) {
    this.cardRotations.set(idx, { rotation, flipH, flipV });
    const cardEl = document.getElementById(`thumb-card-${idx}`);
    if (!cardEl) return;
    const img = cardEl.querySelector('.thumb-img') as HTMLImageElement | null;
    if (!img) return;

    const rot = ((rotation % 360) + 360) % 360;
    const transforms: string[] = [];
    if (rot !== 0) transforms.push(`rotate(${rot}deg)`);
    if (rot === 90 || rot === 270) transforms.push('scale(0.6667)');
    if (flipH) transforms.push('scaleX(-1)');
    if (flipV) transforms.push('scaleY(-1)');

    img.style.transform = transforms.length > 0 ? transforms.join(' ') : 'none';
  }

  public updateRatingFlagBadge(idx: number, rating: number, status: string) {
    const cardEl = document.getElementById(`thumb-card-${idx}`);
    if (!cardEl) return;

    let ratingBadge = cardEl.querySelector(
      '.thumb-badge-rating',
    ) as HTMLElement;
    if (rating > 0) {
      if (!ratingBadge) {
        ratingBadge = document.createElement('div');
        ratingBadge.className = 'thumb-badge-rating';
        cardEl.appendChild(ratingBadge);
      }
      ratingBadge.innerText = '★'.repeat(rating);
    } else if (ratingBadge) {
      ratingBadge.remove();
    }

    let flagBadge = cardEl.querySelector('.thumb-badge-flag') as HTMLElement;
    if (status === 'Pick' || status === 'Reject') {
      if (!flagBadge) {
        flagBadge = document.createElement('div');
        flagBadge.className = 'thumb-badge-flag';
        cardEl.appendChild(flagBadge);
      }
      flagBadge.className = `thumb-badge-flag ${status.toLowerCase()}`;
      flagBadge.innerText = status.toUpperCase();
    } else if (flagBadge) {
      flagBadge.remove();
    }
  }

  public updateThumbnailCardModifiedBadge(idx: number, isModified: boolean) {
    const cardEl = document.getElementById(`thumb-card-${idx}`);
    if (!cardEl) return;

    let modBadge = cardEl.querySelector('.thumb-badge-modified') as HTMLElement;
    if (isModified) {
      if (!modBadge) {
        modBadge = document.createElement('div');
        modBadge.className = 'thumb-badge-modified';
        cardEl.appendChild(modBadge);
      }
      modBadge.innerText = '●';
    } else if (modBadge) {
      modBadge.remove();
    }
  }

  public setThumbnailImage(idx: number, previewUrl: string) {
    this.thumbCache.set(idx, previewUrl);
    const cardEl = document.getElementById(`thumb-card-${idx}`);
    if (cardEl) {
      const existingImg = cardEl.querySelector(
        'img',
      ) as HTMLImageElement | null;
      if (existingImg) {
        if (existingImg.src !== previewUrl) existingImg.src = previewUrl;
      } else {
        const img = document.createElement('img');
        img.className = 'thumb-img';
        img.src = previewUrl;
        const placeholder = cardEl.querySelector('.thumb-icon-placeholder');
        if (placeholder) placeholder.remove();
        cardEl.insertBefore(img, cardEl.firstChild);
      }

      const knownRot = this.cardRotations.get(idx);
      if (knownRot) {
        this.updateThumbnailCardOrientation(
          idx,
          knownRot.rotation,
          knownRot.flipH,
          knownRot.flipV,
        );
      }
    }
    this.delegate.onThumbnailReady?.(idx, previewUrl);
  }

  public getThumbnailUrl(idx: number): string | undefined {
    return this.thumbCache.get(idx);
  }

  public getCardOrientation(
    idx: number,
  ): { rotation: number; flipH: boolean; flipV: boolean } | undefined {
    return this.cardRotations.get(idx);
  }

  public requestThumbnail(idx: number, prioritizeFront: boolean = true): void {
    this.enqueueThumbnail(idx, prioritizeFront);
  }

  public cancelThumbnailRequest(idx: number): void {
    this.cancelThumbnail(idx);
  }

  // --- Concurrency-Controlled Lazy Thumbnail Loading ---
  private cancelThumbnail(idx: number) {
    const qIdx = this.thumbnailQueue.indexOf(idx);
    if (qIdx !== -1) {
      this.thumbnailQueue.splice(qIdx, 1);
    }
  }

  private enqueueThumbnail(idx: number, prioritizeFront: boolean = true) {
    if (idx < 0 || idx >= this.fileEntries.length) return;
    if (this.thumbCache.has(idx) || this.thumbLoadingSet.has(idx)) return;

    const existing = this.thumbnailQueue.indexOf(idx);
    if (existing !== -1) {
      this.thumbnailQueue.splice(existing, 1);
    }
    if (prioritizeFront) {
      this.thumbnailQueue.unshift(idx);
    } else {
      this.thumbnailQueue.push(idx);
    }
    this.processQueue();
  }

  private async processQueue() {
    if (this.activeDecodes >= FilmstripController.MAX_CONCURRENT_THUMBNAILS)
      return;
    if (this.thumbnailQueue.length === 0) return;

    const idx = this.thumbnailQueue.shift();
    if (idx === undefined) return;

    this.activeDecodes++;
    this.thumbLoadingSet.add(idx);

    try {
      await this.loadThumbnailForCard(idx);
    } finally {
      this.thumbLoadingSet.delete(idx);
      this.activeDecodes--;
      this.processQueue();
    }
  }

  public async loadThumbnailForCard(idx: number) {
    const entry = this.fileEntries[idx];
    if (!entry) return;
    if (this.thumbCache.has(idx)) return;
    const gen = this.loadGeneration;

    let createdBlobUrl: string | null = null;
    const bailIfStale = (): boolean => {
      if (gen === this.loadGeneration && this.fileEntries[idx] === entry) {
        return false;
      }
      if (createdBlobUrl) {
        URL.revokeObjectURL(createdBlobUrl);
        createdBlobUrl = null;
      }
      return true;
    };

    try {
      let previewUrl = this.thumbCache.get(idx);
      let cardRot = 0;
      let cardFlipH = false;
      let cardFlipV = false;
      let discoveredCameraName: string | null = null;
      const discoveredInfo: DiscoveredPhotoMetadata = {};
      let hasDiscoveredInfo = false;

      const file = await FolderIntake.getEntryFile(entry);
      if (bailIfStale()) return;
      const cacheKey = `${entry.name}_${file.size}_${file.lastModified}`;

      if (!previewUrl) {
        const cached = await ThumbnailCacheStore.get(cacheKey);
        if (bailIfStale()) return;
        if (cached) {
          if (cached instanceof Blob) {
            previewUrl = URL.createObjectURL(cached);
          } else {
            previewUrl = URL.createObjectURL(cached.blob);
            cardRot = cached.rotation ?? 0;
            cardFlipH = cached.flipH ?? false;
            cardFlipV = cached.flipV ?? false;
            discoveredCameraName = cached.cameraName ?? null;
          }
          createdBlobUrl = previewUrl;
        }
      }

      const absorbSidecar = (sidecarXml: string | null) => {
        if (!sidecarXml) return;
        try {
          const xmp = this.bridge.parseXmp(sidecarXml);
          if (
            xmp.edits?.rotation !== undefined &&
            xmp.edits?.rotation !== null
          ) {
            cardRot = xmp.edits.rotation;
            cardFlipH = xmp.edits.flip_horizontal ?? false;
            cardFlipV = xmp.edits.flip_vertical ?? false;
          }
          discoveredInfo.rating = xmp.rating ?? 0;
          discoveredInfo.status = xmp.status ?? 'Unflagged';
          discoveredInfo.keywords = xmp.keywords;
          discoveredInfo.collections = xmp.collections;
          discoveredInfo.hasEdits = Boolean(sidecarXml);
          hasDiscoveredInfo = true;
        } catch (_) {}
      };

      if (!previewUrl) {
        const arrayBuffer = await file.arrayBuffer();
        if (bailIfStale()) return;
        const { imageSlice, preview } =
          await this.loaderService.decodePreviewInWorker(
            arrayBuffer,
            entry.name,
          );
        const previewBlob = new Blob([new Uint8Array(imageSlice)], {
          type: 'image/jpeg',
        });
        previewUrl = URL.createObjectURL(previewBlob);
        createdBlobUrl = previewUrl;

        const orientation = preview.metadata?.orientation ?? 1;
        const exifOri = decodeExifOrientation(orientation);
        cardRot = exifOri.rotation;
        cardFlipH = exifOri.flipH;
        cardFlipV = exifOri.flipV;
        discoveredCameraName = formatCameraDisplayName(
          preview.metadata?.camera_make,
          preview.metadata?.camera_model,
        );
        if (preview.metadata) {
          discoveredInfo.cameraMake = preview.metadata.camera_make ?? undefined;
          discoveredInfo.cameraModel =
            preview.metadata.camera_model ?? undefined;
          discoveredInfo.lensModel = preview.metadata.lens_model ?? undefined;
          discoveredInfo.focalLength =
            preview.metadata.focal_length ?? undefined;
          discoveredInfo.takenTime = preview.metadata.taken_time ?? undefined;
          hasDiscoveredInfo = true;
        }

        const sidecarXml = await FolderIntake.readSidecarFromDisk(entry);
        if (bailIfStale()) return;
        absorbSidecar(sidecarXml);

        await ThumbnailCacheStore.set(cacheKey, {
          blob: previewBlob,
          rotation: cardRot,
          flipH: cardFlipH,
          flipV: cardFlipV,
          cameraName: discoveredCameraName ?? undefined,
        });
        if (bailIfStale()) return;
      } else if (!this.cardRotations.has(idx)) {
        try {
          const orientation = await readExifOrientationFromBlob(file);
          const exifOri = decodeExifOrientation(orientation);
          cardRot = exifOri.rotation;
          cardFlipH = exifOri.flipH;
          cardFlipV = exifOri.flipV;
        } catch (_) {}
        if (bailIfStale()) return;

        const sidecarXml = await FolderIntake.readSidecarFromDisk(entry);
        if (bailIfStale()) return;
        absorbSidecar(sidecarXml);
      }

      if (bailIfStale()) return;
      if (discoveredCameraName) {
        this.setEntryCameraName(idx, discoveredCameraName);
      }
      if (hasDiscoveredInfo) {
        this.delegate.onPhotoMetadataDiscovered?.(idx, discoveredInfo);
      }
      this.setThumbnailImage(idx, previewUrl);
      createdBlobUrl = null;

      const knownRot = this.cardRotations.get(idx);
      if (knownRot) {
        this.updateThumbnailCardOrientation(
          idx,
          knownRot.rotation,
          knownRot.flipH,
          knownRot.flipV,
        );
      } else {
        this.updateThumbnailCardOrientation(idx, cardRot, cardFlipH, cardFlipV);
      }
    } catch (err) {
      if (createdBlobUrl) {
        URL.revokeObjectURL(createdBlobUrl);
        createdBlobUrl = null;
      }
      if (gen === this.loadGeneration && this.fileEntries[idx] === entry) {
        console.warn(
          `[Filmstrip] Could not extract preview thumbnail for ${entry.name}:`,
          err,
        );
      }
    }
  }

  public dispose(): void {
    this.loadGeneration++;
    if (this.observer) {
      this.observer.disconnect();
      this.observer = null;
    }
    for (const [, oldUrl] of this.thumbCache) {
      URL.revokeObjectURL(oldUrl);
    }
    this.thumbCache.clear();
  }
}
