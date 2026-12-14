import { FolderIntake, type PhotoFileEntry } from '../FolderIntake';
import type { PhotoRecord } from '../services/PhotoLoaderService';
import { formatCameraDisplayName } from '../utils/metadataHeader';
import {
  type AlbumPositionEntry,
  type AlbumReorderResult,
  type AppEffect,
  type BatchCullOutcome,
  type CatalogSortOrder,
  type CollectionMembership,
  type LibraryFilter,
  type LibraryPhotoItem,
  type LibraryScope,
  type PredicateRule,
  type SidebarCounts,
  type SmartAlbumQuery,
  WasmLibrarySession,
} from '../WasmBridge';

export type DarkroomViewMode = 'loupe' | 'grid';

export type BuiltinScopeKind = 'all' | 'raw' | 'picks' | 'rejects';

export interface StoredSmartAlbum {
  id: number;
  name: string;
  query: SmartAlbumQuery;
  builtin?: boolean;
}

export interface LibraryPhotoMetadataPatch {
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

export interface LibraryGridDelegate {
  getThumbnailUrl: (idx: number) => string | undefined;
  getCardOrientation: (
    idx: number,
  ) => { rotation: number; flipH: boolean; flipV: boolean } | undefined;
  onRequestThumbnail: (idx: number, prioritizeFront?: boolean) => void;
  onCancelThumbnail?: (idx: number) => void;
  onSelectPhoto: (idx: number) => void;
  onOpenLoupe: (idx: number) => void;
  onViewModeChanged: (mode: DarkroomViewMode) => void;
  onDrawerStateChanged?: (open: boolean) => void;
  onPersistPhotoMetadata: (
    idx: number,
    patch: Partial<Pick<PhotoRecord, 'rating' | 'status' | 'collections'>>,
  ) => void | Promise<void>;
  onPersistAlbumSequence: (
    albumName: string,
    updates: Array<{ idx: number; collections: CollectionMembership[] }>,
  ) => void | Promise<void>;
}

const SMART_ALBUMS_STORAGE_KEY = 'fp_smart_albums_v1';
const MANUAL_ALBUMS_STORAGE_KEY = 'fp_manual_albums_v1';
const METADATA_SYNC_DEBOUNCE_MS = 250;
const FALLBACK_MAX_RENDER_TILES = 60;

export const BUILTIN_SMART_ALBUMS: StoredSmartAlbum[] = [
  {
    id: -1,
    name: 'Five-Star Selects',
    builtin: true,
    query: {
      match_mode: 'all',
      rules: [{ kind: 'rating', op: 'gte', value: 5 }],
    },
  },
  {
    id: -2,
    name: 'Picked RAWs',
    builtin: true,
    query: {
      match_mode: 'all',
      rules: [
        { kind: 'raw_only', value: true },
        { kind: 'status', op: 'is', value: 'pick' },
      ],
    },
  },
  {
    id: -3,
    name: 'Edited Frames',
    builtin: true,
    query: {
      match_mode: 'all',
      rules: [{ kind: 'has_edits', value: true }],
    },
  },
];

export function toCoreStatus(uiStatus: string): 'pick' | 'reject' | 'none' {
  const lower = uiStatus.trim().toLowerCase();
  if (lower === 'pick') return 'pick';
  if (lower === 'reject') return 'reject';
  return 'none';
}

export function toUiStatus(
  coreStatus: string,
): 'Pick' | 'Reject' | 'Unflagged' {
  const lower = coreStatus.trim().toLowerCase();
  if (lower === 'pick') return 'Pick';
  if (lower === 'reject') return 'Reject';
  return 'Unflagged';
}

function getScopeKey(scope: LibraryScope): string {
  if (scope === 'AllPhotos') return 'all';
  if ('Camera' in scope) return `camera:${scope.Camera.camera_name}`;
  if ('ManualAlbum' in scope) return `album:${scope.ManualAlbum.name}`;
  if ('SmartAlbum' in scope) return `smart:${scope.SmartAlbum.id}`;
  if ('Folder' in scope) return `folder:${scope.Folder.path}`;
  return 'all';
}

function entryKeyFor(entry: PhotoFileEntry): string {
  return entry.relativePath ?? entry.name;
}

interface GridWindow {
  startRow: number;
  endRow: number;
  cols: number;
  totalRows: number;
  rowHeight: number;
}

export class LibraryGridController {
  private session: WasmLibrarySession;
  private delegate: LibraryGridDelegate;

  private entries: PhotoFileEntry[] = [];
  private items: LibraryPhotoItem[] = [];
  private pathToIndex = new Map<string, number>();
  private nameToIndex = new Map<string, number>();

  private cachedVisibleItems: LibraryPhotoItem[] = [];
  private cachedVisiblePaths: string[] = [];

  private viewMode: DarkroomViewMode = 'loupe';
  private drawerOpen = false;
  private isBound = false;
  private gridDirty = false;

  private currentScope: LibraryScope = 'AllPhotos';
  private currentFilter: LibraryFilter = {
    min_rating: 0,
    status_filter: undefined,
    raw_only: false,
    search_query: '',
    hide_derivatives: true,
  };
  private currentSortOrder: CatalogSortOrder = 'FileName';
  private preferredNonAlbumSortOrder: CatalogSortOrder = 'FileName';
  private gridDensity: 'sm' | 'md' | 'lg' = 'md';

  private manualAlbums = new Set<string>();
  private customSmartAlbums: StoredSmartAlbum[] = [];
  private dragMovingPaths: string[] = [];

  private pendingMetadataTimer: ReturnType<typeof setTimeout> | null = null;
  private scrollRafId: number | null = null;
  private resizeObserver: ResizeObserver | null = null;
  private renderedWindow: GridWindow | null = null;
  private mountedIndices = new Set<number>();
  private cleanupFns: Array<() => void> = [];

  constructor(delegate: LibraryGridDelegate) {
    this.delegate = delegate;
    this.session = new WasmLibrarySession();
    this.session.set_sort_order(this.currentSortOrder);
    this.loadPersistedCollections();
  }

  private loadPersistedCollections(): void {
    try {
      const savedAlbums = localStorage.getItem(MANUAL_ALBUMS_STORAGE_KEY);
      if (savedAlbums) {
        const parsed = JSON.parse(savedAlbums) as unknown;
        if (Array.isArray(parsed)) {
          for (const name of parsed) {
            if (typeof name === 'string' && name.trim().length > 0) {
              this.manualAlbums.add(name.trim());
            }
          }
        }
      }
    } catch (err) {
      console.debug('[LibraryGrid] Failed to read saved manual albums:', err);
    }

    try {
      const savedSmart = localStorage.getItem(SMART_ALBUMS_STORAGE_KEY);
      if (savedSmart) {
        const parsed = JSON.parse(savedSmart) as unknown;
        if (Array.isArray(parsed)) {
          this.customSmartAlbums = parsed.filter(
            (a): a is StoredSmartAlbum =>
              typeof a === 'object' &&
              a !== null &&
              typeof (a as StoredSmartAlbum).id === 'number' &&
              typeof (a as StoredSmartAlbum).name === 'string' &&
              typeof (a as StoredSmartAlbum).query === 'object',
          );
        }
      }
    } catch (err) {
      console.debug('[LibraryGrid] Failed to read saved smart albums:', err);
    }
  }

  private savePersistedManualAlbums(): void {
    try {
      localStorage.setItem(
        MANUAL_ALBUMS_STORAGE_KEY,
        JSON.stringify(Array.from(this.manualAlbums)),
      );
    } catch (err) {
      console.debug('[LibraryGrid] Failed to save manual albums:', err);
    }
  }

  private savePersistedSmartAlbums(): void {
    try {
      localStorage.setItem(
        SMART_ALBUMS_STORAGE_KEY,
        JSON.stringify(this.customSmartAlbums),
      );
    } catch (err) {
      console.debug('[LibraryGrid] Failed to save smart albums:', err);
    }
  }

  public bind(): void {
    if (this.isBound) return;
    this.isBound = true;

    const addListener = <K extends keyof HTMLElementEventMap>(
      el: HTMLElement | null,
      type: K,
      handler: (ev: HTMLElementEventMap[K]) => void,
    ) => {
      if (!el) return;
      el.addEventListener(type, handler as EventListener);
      this.cleanupFns.push(() =>
        el.removeEventListener(type, handler as EventListener),
      );
    };

    addListener(document.getElementById('btn-toggle-library'), 'click', () => {
      this.toggleDrawer();
    });
    addListener(document.getElementById('btn-close-library'), 'click', () => {
      this.toggleDrawer(false);
    });
    addListener(document.getElementById('library-backdrop'), 'click', () => {
      this.toggleDrawer(false);
    });

    addListener(document.getElementById('btn-view-loupe'), 'click', () => {
      this.setViewMode('loupe');
    });
    addListener(document.getElementById('btn-view-grid'), 'click', () => {
      this.setViewMode('grid');
    });

    const scopeBtns =
      document.querySelectorAll<HTMLElement>('[data-lib-scope]');
    scopeBtns.forEach((btn) => {
      addListener(btn, 'click', () => {
        const kind = btn.getAttribute(
          'data-lib-scope',
        ) as BuiltinScopeKind | null;
        if (kind) {
          this.selectBuiltinScope(kind);
        }
      });
    });

    const searchInput = document.getElementById(
      'grid-search-input',
    ) as HTMLInputElement | null;
    addListener(searchInput, 'input', () => {
      this.updateFilter({
        search_query: searchInput?.value ?? '',
      });
    });

    const ratingSelect = document.getElementById(
      'grid-rating-filter',
    ) as HTMLSelectElement | null;
    addListener(ratingSelect, 'change', () => {
      const val = Number.parseInt(ratingSelect?.value ?? '0', 10);
      this.updateFilter({ min_rating: Number.isNaN(val) ? 0 : val });
    });

    const flagBtns = document.querySelectorAll<HTMLElement>('[data-grid-flag]');
    flagBtns.forEach((btn) => {
      addListener(btn, 'click', () => {
        const flag = btn.getAttribute('data-grid-flag');
        const nextStatus =
          flag === 'pick' ? 'pick' : flag === 'reject' ? 'reject' : undefined;
        this.updateFilter({ status_filter: nextStatus });
      });
    });

    const sortSelect = document.getElementById(
      'grid-sort-select',
    ) as HTMLSelectElement | null;
    addListener(sortSelect, 'change', () => {
      const nextSort = (sortSelect?.value ?? 'FileName') as CatalogSortOrder;
      this.setSortOrder(nextSort);
    });

    const densityBtns = document.querySelectorAll<HTMLElement>(
      '[data-grid-density]',
    );
    densityBtns.forEach((btn) => {
      addListener(btn, 'click', () => {
        const density = btn.getAttribute('data-grid-density') as
          | 'sm'
          | 'md'
          | 'lg'
          | null;
        if (density) {
          this.setDensity(density);
        }
      });
    });

    addListener(document.getElementById('btn-grid-select-all'), 'click', () => {
      this.selectAll();
    });
    addListener(
      document.getElementById('btn-grid-clear-selection'),
      'click',
      () => {
        this.clearSelection();
      },
    );
    addListener(document.getElementById('btn-grid-add-album'), 'click', () => {
      const select = document.getElementById(
        'grid-batch-album-select',
      ) as HTMLSelectElement | null;
      const albumName = select?.value?.trim();
      if (albumName) {
        this.addSelectionToAlbum(albumName);
      }
    });
    addListener(
      document.getElementById('btn-grid-reset-filters'),
      'click',
      () => {
        this.resetFiltersAndScope();
      },
    );

    const newAlbumInput = document.getElementById(
      'input-new-manual-album',
    ) as HTMLInputElement | null;
    const createAlbum = () => {
      const name = newAlbumInput?.value.trim() ?? '';
      if (!name) return;
      this.createManualAlbum(name);
      if (newAlbumInput) newAlbumInput.value = '';
    };
    addListener(
      document.getElementById('btn-create-manual-album'),
      'click',
      createAlbum,
    );
    addListener(newAlbumInput, 'keydown', (e: KeyboardEvent) => {
      if (e.key === 'Enter') {
        e.preventDefault();
        createAlbum();
      }
    });

    addListener(
      document.getElementById('btn-toggle-smart-builder'),
      'click',
      () => {
        document
          .getElementById('smart-album-builder')
          ?.classList.toggle('hidden');
      },
    );
    addListener(
      document.getElementById('btn-cancel-smart-album'),
      'click',
      () => {
        document.getElementById('smart-album-builder')?.classList.add('hidden');
      },
    );
    addListener(
      document.getElementById('btn-save-smart-album'),
      'click',
      () => {
        this.saveSmartAlbumFromBuilder();
      },
    );

    const scrollContainer = document.querySelector(
      '.contact-sheet-scroll',
    ) as HTMLElement | null;
    if (scrollContainer) {
      addListener(scrollContainer, 'scroll', () => {
        this.scheduleScrollWindowUpdate();
      });
      if (typeof ResizeObserver !== 'undefined') {
        this.resizeObserver = new ResizeObserver(() => {
          if (this.viewMode === 'grid') {
            this.renderedWindow = null;
            this.renderVisibleWindow();
          }
        });
        this.resizeObserver.observe(scrollContainer);
      }
    }

    this.renderSidebar();
    this.syncToolbarControls();
    this.renderGrid(true);
  }

  private scheduleScrollWindowUpdate(): void {
    if (this.viewMode !== 'grid' || this.scrollRafId !== null) return;
    if (typeof requestAnimationFrame !== 'function') {
      this.updateVirtualWindowOnScroll();
      return;
    }
    this.scrollRafId = requestAnimationFrame(() => {
      this.scrollRafId = null;
      this.updateVirtualWindowOnScroll();
    });
  }

  private updateVirtualWindowOnScroll(): void {
    if (this.viewMode !== 'grid') return;
    const nextWindow = this.computeGridWindow(this.cachedVisibleItems.length);
    if (
      this.renderedWindow &&
      this.renderedWindow.startRow === nextWindow.startRow &&
      this.renderedWindow.endRow === nextWindow.endRow &&
      this.renderedWindow.cols === nextWindow.cols
    ) {
      return;
    }
    this.renderVisibleWindow();
  }

  private resolveItemIndex(pathOrName: string): number | undefined {
    const exact = this.pathToIndex.get(pathOrName);
    if (exact !== undefined) return exact;
    return this.nameToIndex.get(pathOrName);
  }

  public getViewMode(): DarkroomViewMode {
    return this.viewMode;
  }

  public setViewMode(mode: DarkroomViewMode): void {
    if (this.viewMode === mode) return;
    this.viewMode = mode;

    const canvasWrapper = document.getElementById('canvas-wrapper');
    const filmstrip = document.querySelector(
      '.filmstrip-container',
    ) as HTMLElement | null;
    const gridView = document.getElementById('contact-sheet-view');
    const btnLoupe = document.getElementById('btn-view-loupe');
    const btnGrid = document.getElementById('btn-view-grid');

    const isGrid = mode === 'grid';
    canvasWrapper?.classList.toggle('hidden', isGrid);
    filmstrip?.classList.toggle('hidden', isGrid);
    gridView?.classList.toggle('hidden', !isGrid);

    btnLoupe?.classList.toggle('active', !isGrid);
    btnLoupe?.setAttribute('aria-pressed', String(!isGrid));
    btnGrid?.classList.toggle('active', isGrid);
    btnGrid?.setAttribute('aria-pressed', String(isGrid));

    if (isGrid) {
      if (this.pendingMetadataTimer !== null) {
        this.flushPendingMetadata(true);
      } else {
        this.renderGrid(true);
      }
    }
    this.delegate.onViewModeChanged(mode);
  }

  public toggleViewMode(): void {
    this.setViewMode(this.viewMode === 'loupe' ? 'grid' : 'loupe');
  }

  public isDrawerOpen(): boolean {
    return this.drawerOpen;
  }

  public toggleDrawer(force?: boolean): void {
    const nextOpen = force !== undefined ? force : !this.drawerOpen;
    if (this.drawerOpen === nextOpen) return;
    this.drawerOpen = nextOpen;

    document
      .getElementById('library-drawer')
      ?.classList.toggle('hidden', !nextOpen);
    document
      .getElementById('library-backdrop')
      ?.classList.toggle('hidden', !nextOpen);

    const btn = document.getElementById('btn-toggle-library');
    btn?.classList.toggle('active', nextOpen);
    btn?.setAttribute('aria-expanded', String(nextOpen));

    if (nextOpen) {
      this.renderSidebar();
    }
    this.delegate.onDrawerStateChanged?.(nextOpen);
  }

  public setEntries(
    entries: PhotoFileEntry[],
    getRecord?: (entryName: string) => PhotoRecord | undefined,
  ): void {
    if (this.pendingMetadataTimer !== null) {
      clearTimeout(this.pendingMetadataTimer);
      this.pendingMetadataTimer = null;
    }

    this.entries = entries;
    this.pathToIndex.clear();
    this.nameToIndex.clear();
    this.mountedIndices.clear();
    this.renderedWindow = null;

    this.items = entries.map((entry, idx) => {
      const path = entryKeyFor(entry);
      this.pathToIndex.set(path, idx);
      if (!this.nameToIndex.has(entry.name)) {
        this.nameToIndex.set(entry.name, idx);
      }
      const rec = getRecord?.(entry.name);
      if (rec?.collections) {
        for (const col of rec.collections) {
          this.manualAlbums.add(col.album_name);
        }
      }
      const fileMtimeSec = entry.file
        ? Math.floor(entry.file.lastModified / 1000)
        : undefined;
      return {
        path,
        file_name: entry.name,
        taken_time: fileMtimeSec,
        rating: rec?.rating ?? 0,
        status: toCoreStatus(rec?.status ?? 'Unflagged'),
        has_edits: rec?.hasSidecarOnDisk ?? false,
        keywords:
          rec?.keywords && rec.keywords.length > 0
            ? rec.keywords.join(', ')
            : undefined,
        album_memberships: rec?.collections ? [...rec.collections] : [],
        is_raw: FolderIntake.isRawExtension(entry.name),
      };
    });

    this.session.set_photos(this.items);
    if (entries.length > 0 && !this.session.active_path()) {
      this.session.select_single(entryKeyFor(entries[0]));
    }
    this.refreshVisibleCache();
    this.renderSidebar();
    this.renderGrid(true);
  }

  public syncActivePhoto(pathOrName: string): void {
    const idx = this.resolveItemIndex(pathOrName);
    if (idx === undefined) return;
    const item = this.items[idx];
    if (!item) return;
    if ((this.session.selected_paths() as string[]).length <= 1) {
      this.session.select_single(item.path);
    }
    this.syncGridSelectionClasses();
  }

  public updatePhotoMetadata(
    pathOrName: string,
    patch: LibraryPhotoMetadataPatch,
    immediate: boolean = true,
  ): void {
    const idx = this.resolveItemIndex(pathOrName);
    if (idx === undefined) return;
    const item = this.items[idx];
    if (!item) return;

    let changed = false;
    if (
      patch.cameraMake !== undefined &&
      item.camera_make !== patch.cameraMake
    ) {
      item.camera_make = patch.cameraMake;
      changed = true;
    }
    if (
      patch.cameraModel !== undefined &&
      item.camera_model !== patch.cameraModel
    ) {
      item.camera_model = patch.cameraModel;
      changed = true;
    }
    if (patch.lensModel !== undefined && item.lens_model !== patch.lensModel) {
      item.lens_model = patch.lensModel;
      changed = true;
    }
    if (
      patch.focalLength !== undefined &&
      item.focal_length !== patch.focalLength
    ) {
      item.focal_length = patch.focalLength;
      changed = true;
    }
    if (patch.takenTime !== undefined && item.taken_time !== patch.takenTime) {
      item.taken_time = patch.takenTime;
      changed = true;
    }
    if (patch.rating !== undefined && item.rating !== patch.rating) {
      item.rating = patch.rating;
      changed = true;
    }
    if (patch.status !== undefined) {
      const nextStatus = toCoreStatus(patch.status);
      if (item.status !== nextStatus) {
        item.status = nextStatus;
        changed = true;
      }
    }
    if (patch.hasEdits !== undefined && item.has_edits !== patch.hasEdits) {
      item.has_edits = patch.hasEdits;
      changed = true;
    }
    if (patch.keywords !== undefined) {
      const nextKw =
        patch.keywords.length > 0 ? patch.keywords.join(', ') : undefined;
      if (item.keywords !== nextKw) {
        item.keywords = nextKw;
        changed = true;
      }
    }
    if (patch.collections !== undefined) {
      item.album_memberships = [...patch.collections];
      for (const col of patch.collections) {
        this.manualAlbums.add(col.album_name);
      }
      changed = true;
    }

    if (!changed) return;

    this.patchMountedTileMetadata(idx, item);

    if (immediate) {
      if (this.pendingMetadataTimer !== null) {
        clearTimeout(this.pendingMetadataTimer);
        this.pendingMetadataTimer = null;
      }
      this.flushPendingMetadata(true);
    } else if (this.pendingMetadataTimer === null) {
      this.pendingMetadataTimer = setTimeout(() => {
        this.pendingMetadataTimer = null;
        this.flushPendingMetadata(false);
      }, METADATA_SYNC_DEBOUNCE_MS);
    }
  }

  private flushPendingMetadata(forceRender: boolean): void {
    const prevPaths = this.cachedVisiblePaths;
    const prevSelected = this.session.selected_paths() as string[];
    const prevActive = this.session.active_path();

    this.session.set_photos(this.items);
    this.restoreSessionSelection(prevSelected, prevActive);
    this.refreshVisibleCache();
    this.renderSidebar();

    if (forceRender || !this.pathsEqual(prevPaths, this.cachedVisiblePaths)) {
      this.renderGrid(true);
    }
  }

  private pathsEqual(a: string[], b: string[]): boolean {
    if (a.length !== b.length) return false;
    for (let i = 0; i < a.length; i++) {
      if (a[i] !== b[i]) return false;
    }
    return true;
  }

  private refreshVisibleCache(): void {
    this.cachedVisibleItems =
      this.session.visible_items() as LibraryPhotoItem[];
    this.cachedVisiblePaths = this.cachedVisibleItems.map((it) => it.path);
  }

  private restoreSessionSelection(
    selected: string[],
    active: string | undefined,
  ): void {
    this.session.clear_selection();
    for (const p of selected) {
      this.session.toggle_select(p);
    }
    if (active && selected.includes(active) && selected.length === 1) {
      this.session.select_single(active);
    }
  }

  public notifyThumbnailReady(idx: number, previewUrl: string): void {
    const card = document.getElementById(`grid-tile-${idx}`);
    if (!card) return;
    const existingImg = card.querySelector(
      '.grid-tile-img',
    ) as HTMLImageElement | null;
    if (existingImg) {
      if (existingImg.src !== previewUrl) existingImg.src = previewUrl;
    } else {
      const thumbBox = card.querySelector('.grid-tile-thumb');
      if (thumbBox) {
        thumbBox.querySelector('.grid-tile-placeholder')?.remove();
        const img = document.createElement('img');
        img.className = 'grid-tile-img';
        img.src = previewUrl;
        img.alt = this.entries[idx]?.name ?? '';
        thumbBox.prepend(img);
      }
    }
    const ori = this.delegate.getCardOrientation(idx);
    if (ori) {
      this.applyTileOrientation(card, ori.rotation, ori.flipH, ori.flipV);
    }
  }

  public selectBuiltinScope(kind: BuiltinScopeKind): void {
    this.currentScope = 'AllPhotos';
    this.session.set_scope('AllPhotos');
    if (this.currentSortOrder === 'CustomSequence') {
      this.currentSortOrder = this.preferredNonAlbumSortOrder;
      this.session.set_sort_order(this.currentSortOrder);
    }
    this.currentFilter = {
      ...this.currentFilter,
      raw_only: kind === 'raw',
      status_filter:
        kind === 'picks' ? 'pick' : kind === 'rejects' ? 'reject' : undefined,
    };
    this.session.set_filter(this.currentFilter);
    this.refreshVisibleCache();
    this.resetScrollTop();
    this.syncToolbarControls();
    this.renderSidebar();
    this.renderGrid(true);
  }

  public selectCameraScope(cameraName: string): void {
    this.currentScope = { Camera: { camera_name: cameraName } };
    this.session.set_scope(this.currentScope);
    if (this.currentSortOrder === 'CustomSequence') {
      this.currentSortOrder = this.preferredNonAlbumSortOrder;
      this.session.set_sort_order(this.currentSortOrder);
    }
    this.refreshVisibleCache();
    this.resetScrollTop();
    this.syncToolbarControls();
    this.renderSidebar();
    this.renderGrid(true);
  }

  public selectManualAlbum(albumName: string): void {
    this.manualAlbums.add(albumName);
    this.currentScope = { ManualAlbum: { name: albumName } };
    this.session.set_scope(this.currentScope);
    this.currentSortOrder = 'CustomSequence';
    this.session.set_sort_order('CustomSequence');
    this.currentFilter = {
      ...this.currentFilter,
      raw_only: false,
      status_filter: undefined,
    };
    this.session.set_filter(this.currentFilter);
    this.refreshVisibleCache();
    this.resetScrollTop();
    this.syncToolbarControls();
    this.renderSidebar();
    this.renderGrid(true);
  }

  public selectSmartAlbum(album: StoredSmartAlbum): void {
    this.currentScope = {
      SmartAlbum: {
        id: album.id,
        name: album.name,
        query: album.query,
      },
    };
    this.session.set_scope(this.currentScope);
    if (this.currentSortOrder === 'CustomSequence') {
      this.currentSortOrder = this.preferredNonAlbumSortOrder;
      this.session.set_sort_order(this.currentSortOrder);
    }
    this.currentFilter = {
      ...this.currentFilter,
      raw_only: false,
      status_filter: undefined,
    };
    this.session.set_filter(this.currentFilter);
    this.refreshVisibleCache();
    this.resetScrollTop();
    this.syncToolbarControls();
    this.renderSidebar();
    this.renderGrid(true);
  }

  public createManualAlbum(albumName: string): void {
    const trimmed = albumName.trim();
    if (!trimmed) return;
    this.manualAlbums.add(trimmed);
    this.savePersistedManualAlbums();
    if ((this.session.selected_paths() as string[]).length > 0) {
      this.addSelectionToAlbum(trimmed);
    } else {
      this.renderSidebar();
      this.renderBatchAlbumOptions();
    }
  }

  public addSelectionToAlbum(albumName: string): void {
    const trimmed = albumName.trim();
    if (!trimmed) return;
    this.manualAlbums.add(trimmed);
    this.savePersistedManualAlbums();

    const selected = this.getSelectedOrActivePaths();
    if (selected.length === 0) {
      this.renderSidebar();
      return;
    }

    let maxPos = 0;
    for (const item of this.items) {
      const m = item.album_memberships.find((c) => c.album_name === trimmed);
      if (m && m.position > maxPos) {
        maxPos = m.position;
      }
    }

    const updatedIndices: Array<{
      idx: number;
      collections: CollectionMembership[];
    }> = [];
    for (const path of selected) {
      const idx = this.resolveItemIndex(path);
      if (idx === undefined) continue;
      const item = this.items[idx];
      if (!item.album_memberships.some((c) => c.album_name === trimmed)) {
        maxPos += 1000;
        item.album_memberships.push({ album_name: trimmed, position: maxPos });
        updatedIndices.push({
          idx,
          collections: [...item.album_memberships],
        });
      }
    }

    const prevSelected = this.session.selected_paths() as string[];
    const prevActive = this.session.active_path();
    this.session.set_photos(this.items);
    this.restoreSessionSelection(prevSelected, prevActive);
    this.refreshVisibleCache();

    for (const u of updatedIndices) {
      void this.delegate.onPersistPhotoMetadata(u.idx, {
        collections: u.collections,
      });
    }

    this.renderSidebar();
    this.renderGrid(true);
  }

  public updateFilter(partial: Partial<LibraryFilter>): void {
    this.currentFilter = {
      ...this.currentFilter,
      ...partial,
    };
    this.session.set_filter(this.currentFilter);
    this.refreshVisibleCache();
    this.resetScrollTop();
    this.syncToolbarControls();
    this.renderSidebar();
    this.renderGrid(true);
  }

  public resetFiltersAndScope(): void {
    this.currentScope = 'AllPhotos';
    this.currentFilter = {
      min_rating: 0,
      status_filter: undefined,
      raw_only: false,
      search_query: '',
      hide_derivatives: true,
    };
    this.session.set_scope(this.currentScope);
    this.session.set_filter(this.currentFilter);
    this.refreshVisibleCache();
    this.resetScrollTop();
    this.syncToolbarControls();
    this.renderSidebar();
    this.renderGrid(true);
  }

  public setSortOrder(sortOrder: CatalogSortOrder): void {
    this.currentSortOrder = sortOrder;
    if (sortOrder !== 'CustomSequence') {
      this.preferredNonAlbumSortOrder = sortOrder;
    }
    this.session.set_sort_order(sortOrder);
    this.refreshVisibleCache();
    this.resetScrollTop();
    this.syncToolbarControls();
    this.renderGrid(true);
  }

  public setDensity(density: 'sm' | 'md' | 'lg'): void {
    this.gridDensity = density;
    const grid = document.getElementById('contact-sheet-grid');
    if (grid) {
      grid.classList.remove('density-sm', 'density-md', 'density-lg');
      grid.classList.add(`density-${density}`);
    }
    document
      .querySelectorAll<HTMLElement>('[data-grid-density]')
      .forEach((btn) => {
        btn.classList.toggle(
          'active',
          btn.getAttribute('data-grid-density') === density,
        );
      });
    this.renderedWindow = null;
    if (this.viewMode === 'grid') {
      this.renderVisibleWindow();
    }
  }

  public getSelectedPaths(): string[] {
    return this.session.selected_paths() as string[];
  }

  public getVisiblePaths(): string[] {
    return this.cachedVisiblePaths;
  }

  public getSidebarCounts(): SidebarCounts {
    return this.session.sidebar_counts() as SidebarCounts;
  }

  public selectAll(): void {
    this.session.select_all();
    this.syncGridSelectionClasses();
  }

  public clearSelection(): void {
    const active = this.session.active_path();
    this.session.clear_selection();
    if (active) {
      this.session.select_single(active);
    }
    this.syncGridSelectionClasses();
  }

  public moveSelection(
    dir: 'left' | 'right' | 'up' | 'down',
    extend: boolean,
  ): void {
    const cols = this.computeGridColumns();
    const targetPath = this.session.move_selection(dir, cols, extend);
    if (!targetPath) return;

    this.ensurePathInView(targetPath, cols);
    this.syncGridSelectionClasses();
    const idx = this.resolveItemIndex(targetPath);
    if (idx !== undefined) {
      if (!extend) {
        this.delegate.onSelectPhoto(idx);
      }
      const tile = document.getElementById(`grid-tile-${idx}`);
      tile?.scrollIntoView?.({ block: 'nearest', inline: 'nearest' });
    }
  }

  private ensurePathInView(targetPath: string, cols: number): void {
    const scrollContainer = document.querySelector(
      '.contact-sheet-scroll',
    ) as HTMLElement | null;
    if (!scrollContainer || scrollContainer.clientHeight <= 0) return;

    const visiblePos = this.cachedVisiblePaths.indexOf(targetPath);
    if (visiblePos < 0) return;

    const win = this.computeGridWindow(this.cachedVisibleItems.length);
    const row = Math.floor(visiblePos / Math.max(1, cols));
    const rowTop = row * win.rowHeight;
    const rowBottom = rowTop + win.rowHeight;
    if (rowTop < scrollContainer.scrollTop) {
      scrollContainer.scrollTop = rowTop;
      this.renderVisibleWindow();
    } else if (
      rowBottom >
      scrollContainer.scrollTop + scrollContainer.clientHeight
    ) {
      scrollContainer.scrollTop = rowBottom - scrollContainer.clientHeight;
      this.renderVisibleWindow();
    }
  }

  public applyBatchRating(rating: number): string[] {
    const outcome = this.session.apply_batch_rating(rating) as BatchCullOutcome;
    this.applyBatchCullOutcome(outcome);
    return outcome.affected_paths;
  }

  public applyBatchStatus(uiStatus: string): string[] {
    const outcome = this.session.apply_batch_status(
      toCoreStatus(uiStatus),
    ) as BatchCullOutcome;
    this.applyBatchCullOutcome(outcome);
    return outcome.affected_paths;
  }

  public toggleBatchStatus(targetFlag: 'Pick' | 'Reject'): string[] {
    const targets = this.getSelectedOrActivePaths();
    if (targets.length === 0) return [];
    const targetCore = toCoreStatus(targetFlag);
    const allMatch = targets.every((path) => {
      const idx = this.resolveItemIndex(path);
      return idx !== undefined && this.items[idx]?.status === targetCore;
    });
    return this.applyBatchStatus(allMatch ? 'Unflagged' : targetFlag);
  }

  private applyBatchCullOutcome(outcome: BatchCullOutcome): void {
    for (const effect of outcome.effects) {
      this.processAppEffect(effect);
    }
    this.refreshVisibleCache();
    this.renderSidebar();
    this.renderGrid(true);
  }

  private processAppEffect(effect: AppEffect): void {
    if (typeof effect !== 'object' || effect === null) return;
    if ('PersistBatchRating' in effect) {
      const { photo_ids, rating } = effect.PersistBatchRating;
      for (const path of photo_ids) {
        const idx = this.resolveItemIndex(path);
        if (idx === undefined) continue;
        if (this.items[idx]) this.items[idx].rating = rating;
        void this.delegate.onPersistPhotoMetadata(idx, { rating });
      }
    } else if ('PersistBatchStatus' in effect) {
      const { photo_ids, status } = effect.PersistBatchStatus;
      const uiStatus = toUiStatus(status);
      for (const path of photo_ids) {
        const idx = this.resolveItemIndex(path);
        if (idx === undefined) continue;
        if (this.items[idx]) this.items[idx].status = status;
        void this.delegate.onPersistPhotoMetadata(idx, { status: uiStatus });
      }
    } else if ('PrefetchRawPreview' in effect) {
      for (const path of effect.PrefetchRawPreview.photo_ids) {
        const idx = this.resolveItemIndex(path);
        if (idx !== undefined && !this.delegate.getThumbnailUrl(idx)) {
          this.delegate.onRequestThumbnail(idx, false);
        }
      }
    }
  }

  public reorderActiveManualAlbum(
    movingPaths: string[],
    insertionIndex: number,
  ): AlbumPositionEntry[] {
    if (
      typeof this.currentScope !== 'object' ||
      !('ManualAlbum' in this.currentScope)
    ) {
      return [];
    }
    const albumName = this.currentScope.ManualAlbum.name;
    const result = this.session.reorder_manual_album_selection(
      albumName,
      movingPaths,
      insertionIndex,
    ) as AlbumReorderResult;

    const updates: Array<{
      idx: number;
      collections: CollectionMembership[];
    }> = [];
    for (const posEntry of result.ordered_positions) {
      const idx = this.resolveItemIndex(posEntry.photo_id);
      if (idx === undefined) continue;
      const item = this.items[idx];
      const existing = item.album_memberships.find(
        (m) => m.album_name === albumName,
      );
      if (existing) {
        existing.position = posEntry.position;
      } else {
        item.album_memberships.push({
          album_name: albumName,
          position: posEntry.position,
        });
      }
      updates.push({ idx, collections: [...item.album_memberships] });
    }

    if (updates.length > 0) {
      void this.delegate.onPersistAlbumSequence(albumName, updates);
    }
    this.refreshVisibleCache();
    this.renderGrid(true);
    return result.ordered_positions;
  }

  private getSelectedOrActivePaths(): string[] {
    const selected = this.session.selected_paths() as string[];
    if (selected.length > 0) return selected;
    const active = this.session.active_path();
    return active ? [active] : [];
  }

  private saveSmartAlbumFromBuilder(): void {
    const nameEl = document.getElementById(
      'smart-album-name',
    ) as HTMLInputElement | null;
    const modeEl = document.getElementById(
      'smart-album-match-mode',
    ) as HTMLSelectElement | null;
    const ratingEl = document.getElementById(
      'smart-rule-min-rating',
    ) as HTMLSelectElement | null;
    const statusEl = document.getElementById(
      'smart-rule-status',
    ) as HTMLSelectElement | null;
    const rawEl = document.getElementById(
      'smart-rule-raw-only',
    ) as HTMLInputElement | null;
    const editsEl = document.getElementById(
      'smart-rule-has-edits',
    ) as HTMLInputElement | null;
    const kwEl = document.getElementById(
      'smart-rule-keyword',
    ) as HTMLInputElement | null;

    const rules: PredicateRule[] = [];
    const minRating = Number.parseInt(ratingEl?.value ?? '0', 10);
    if (minRating > 0) {
      rules.push({ kind: 'rating', op: 'gte', value: minRating });
    }
    const statusVal = statusEl?.value ?? 'any';
    if (statusVal !== 'any') {
      rules.push({ kind: 'status', op: 'is', value: toCoreStatus(statusVal) });
    }
    if (rawEl?.checked) {
      rules.push({ kind: 'raw_only', value: true });
    }
    if (editsEl?.checked) {
      rules.push({ kind: 'has_edits', value: true });
    }
    const keyword = kwEl?.value.trim() ?? '';
    if (keyword.length > 0) {
      rules.push({ kind: 'keyword', op: 'contains', value: keyword });
    }

    const name =
      nameEl?.value.trim() ||
      `Smart Album ${this.customSmartAlbums.length + 1}`;
    const matchMode = modeEl?.value === 'any' ? 'any' : 'all';
    const nextId =
      this.customSmartAlbums.reduce((maxId, a) => Math.max(maxId, a.id), 0) + 1;

    const album: StoredSmartAlbum = {
      id: nextId,
      name,
      query: {
        match_mode: matchMode,
        rules,
      },
    };

    this.customSmartAlbums.push(album);
    this.savePersistedSmartAlbums();

    if (nameEl) nameEl.value = '';
    if (kwEl) kwEl.value = '';
    if (rawEl) rawEl.checked = false;
    if (editsEl) editsEl.checked = false;
    if (ratingEl) ratingEl.value = '0';
    if (statusEl) statusEl.value = 'any';
    document.getElementById('smart-album-builder')?.classList.add('hidden');

    this.selectSmartAlbum(album);
  }

  public getAllSmartAlbums(): StoredSmartAlbum[] {
    return [...BUILTIN_SMART_ALBUMS, ...this.customSmartAlbums];
  }

  private renderSidebar(): void {
    const counts = this.session.sidebar_counts() as SidebarCounts;

    const setBadge = (id: string, value: number) => {
      const el = document.getElementById(id);
      if (el) el.textContent = String(value);
    };
    setBadge('lib-count-all', counts.total);
    setBadge('lib-count-raw', counts.raw_count);
    setBadge('lib-count-picks', counts.picks);
    setBadge('lib-count-rejects', counts.rejects);

    const activeBuiltin: BuiltinScopeKind | null =
      this.currentScope === 'AllPhotos'
        ? this.currentFilter.status_filter === 'pick'
          ? 'picks'
          : this.currentFilter.status_filter === 'reject'
            ? 'rejects'
            : this.currentFilter.raw_only
              ? 'raw'
              : 'all'
        : null;

    document
      .querySelectorAll<HTMLElement>('[data-lib-scope]')
      .forEach((btn) => {
        btn.classList.toggle(
          'active',
          btn.getAttribute('data-lib-scope') === activeBuiltin,
        );
      });

    // Per-Camera rows
    const cameraList = document.getElementById('library-camera-list');
    if (cameraList) {
      cameraList.innerHTML = '';
      if (counts.cameras.length === 0) {
        const empty = document.createElement('div');
        empty.className = 'library-empty-note';
        empty.textContent = 'No camera EXIF detected yet';
        cameraList.appendChild(empty);
      } else {
        for (const cam of counts.cameras) {
          const btn = document.createElement('button');
          btn.type = 'button';
          btn.className = 'library-nav-item';
          const isActive =
            typeof this.currentScope === 'object' &&
            'Camera' in this.currentScope &&
            this.currentScope.Camera.camera_name === cam.camera_name;
          btn.classList.toggle('active', isActive);
          btn.innerHTML = `<span class="library-nav-label"></span><span class="library-count-badge">${cam.count}</span>`;
          const labelSpan = btn.querySelector('.library-nav-label');
          if (labelSpan) labelSpan.textContent = cam.camera_name;
          btn.addEventListener('click', () =>
            this.selectCameraScope(cam.camera_name),
          );
          cameraList.appendChild(btn);
        }
      }
    }

    // Manual Albums
    const albumList = document.getElementById('library-album-list');
    if (albumList) {
      albumList.innerHTML = '';
      const albumCounts = new Map<string, number>();
      for (const name of this.manualAlbums) {
        albumCounts.set(name, 0);
      }
      for (const item of this.items) {
        for (const m of item.album_memberships) {
          albumCounts.set(
            m.album_name,
            (albumCounts.get(m.album_name) ?? 0) + 1,
          );
        }
      }

      const sortedAlbums = Array.from(albumCounts.entries()).sort((a, b) =>
        a[0].localeCompare(b[0]),
      );
      if (sortedAlbums.length === 0) {
        const empty = document.createElement('div');
        empty.className = 'library-empty-note';
        empty.textContent = 'Create an album to sequence selects';
        albumList.appendChild(empty);
      } else {
        for (const [name, count] of sortedAlbums) {
          const btn = document.createElement('button');
          btn.type = 'button';
          btn.className = 'library-nav-item';
          const isActive =
            typeof this.currentScope === 'object' &&
            'ManualAlbum' in this.currentScope &&
            this.currentScope.ManualAlbum.name === name;
          btn.classList.toggle('active', isActive);
          btn.innerHTML = `<span class="library-nav-label"></span><span class="library-count-badge">${count}</span>`;
          const labelSpan = btn.querySelector('.library-nav-label');
          if (labelSpan) labelSpan.textContent = name;
          btn.addEventListener('click', () => this.selectManualAlbum(name));
          btn.addEventListener('dragover', (e) => {
            e.preventDefault();
            btn.classList.add('drag-over');
          });
          btn.addEventListener('dragleave', () => {
            btn.classList.remove('drag-over');
          });
          btn.addEventListener('drop', (e) => {
            e.preventDefault();
            btn.classList.remove('drag-over');
            if (this.dragMovingPaths.length > 0) {
              this.restoreSessionSelection(
                this.dragMovingPaths,
                this.dragMovingPaths[0],
              );
              this.addSelectionToAlbum(name);
              this.dragMovingPaths = [];
            }
          });
          albumList.appendChild(btn);
        }
      }
    }

    // Smart Albums
    const smartList = document.getElementById('library-smart-album-list');
    if (smartList) {
      smartList.innerHTML = '';
      for (const smart of this.getAllSmartAlbums()) {
        const btn = document.createElement('button');
        btn.type = 'button';
        btn.className = 'library-nav-item';
        const isActive =
          typeof this.currentScope === 'object' &&
          'SmartAlbum' in this.currentScope &&
          this.currentScope.SmartAlbum.id === smart.id;
        btn.classList.toggle('active', isActive);
        btn.innerHTML = `<span class="library-nav-label"></span><span class="library-count-badge">${smart.builtin ? 'Auto' : 'Rule'}</span>`;
        const labelSpan = btn.querySelector('.library-nav-label');
        if (labelSpan) labelSpan.textContent = smart.name;
        btn.addEventListener('click', () => this.selectSmartAlbum(smart));
        smartList.appendChild(btn);
      }
    }

    this.renderBatchAlbumOptions();
  }

  private renderBatchAlbumOptions(): void {
    const select = document.getElementById(
      'grid-batch-album-select',
    ) as HTMLSelectElement | null;
    if (!select) return;
    const prevValue = select.value;
    select.innerHTML = '';

    const placeholder = document.createElement('option');
    placeholder.value = '';
    placeholder.textContent =
      this.manualAlbums.size > 0 ? 'Add to Album...' : 'No Albums Yet';
    select.appendChild(placeholder);

    for (const name of Array.from(this.manualAlbums).sort()) {
      const opt = document.createElement('option');
      opt.value = name;
      opt.textContent = name;
      select.appendChild(opt);
    }
    if (prevValue && this.manualAlbums.has(prevValue)) {
      select.value = prevValue;
    }
  }

  private syncToolbarControls(): void {
    const searchInput = document.getElementById(
      'grid-search-input',
    ) as HTMLInputElement | null;
    if (searchInput && searchInput.value !== this.currentFilter.search_query) {
      searchInput.value = this.currentFilter.search_query;
    }
    const ratingSelect = document.getElementById(
      'grid-rating-filter',
    ) as HTMLSelectElement | null;
    if (ratingSelect) {
      ratingSelect.value = String(this.currentFilter.min_rating);
    }
    const sortSelect = document.getElementById(
      'grid-sort-select',
    ) as HTMLSelectElement | null;
    if (sortSelect) {
      sortSelect.value = this.currentSortOrder;
    }

    const activeFlag = this.currentFilter.status_filter ?? 'all';
    document
      .querySelectorAll<HTMLElement>('[data-grid-flag]')
      .forEach((btn) => {
        btn.classList.toggle(
          'active',
          btn.getAttribute('data-grid-flag') === activeFlag,
        );
      });

    const scopeTitle = document.getElementById('grid-scope-title');
    if (scopeTitle) {
      scopeTitle.textContent = this.describeCurrentScope();
    }
  }

  private describeCurrentScope(): string {
    if (this.currentScope === 'AllPhotos') {
      if (this.currentFilter.raw_only) return 'RAW Negatives';
      if (this.currentFilter.status_filter === 'pick') return 'Picks';
      if (this.currentFilter.status_filter === 'reject') return 'Rejects';
      return 'All Photos';
    }
    if ('Camera' in this.currentScope) {
      return this.currentScope.Camera.camera_name;
    }
    if ('ManualAlbum' in this.currentScope) {
      return `Album: ${this.currentScope.ManualAlbum.name}`;
    }
    if ('SmartAlbum' in this.currentScope) {
      return `Smart: ${this.currentScope.SmartAlbum.name}`;
    }
    return 'All Photos';
  }

  private resetScrollTop(): void {
    const scrollContainer = document.querySelector(
      '.contact-sheet-scroll',
    ) as HTMLElement | null;
    if (scrollContainer) {
      scrollContainer.scrollTop = 0;
    }
    this.renderedWindow = null;
  }

  private renderGrid(forceWindow: boolean = false): void {
    const countLabel = document.getElementById('grid-count-label');
    if (countLabel) {
      const total = this.items.length;
      const visibleCount = this.cachedVisibleItems.length;
      countLabel.textContent =
        visibleCount === total
          ? `${total} ${total === 1 ? 'Photo' : 'Photos'}`
          : `${visibleCount} of ${total}`;
    }

    if (this.viewMode !== 'grid') {
      this.gridDirty = true;
      return;
    }
    if (!forceWindow && !this.gridDirty && this.renderedWindow !== null) {
      return;
    }
    this.gridDirty = false;
    this.renderedWindow = null;
    this.renderVisibleWindow();
  }

  private computeGridWindow(total: number): GridWindow {
    const minCardWidth =
      this.gridDensity === 'sm' ? 150 : this.gridDensity === 'lg' ? 280 : 210;
    const gap =
      this.gridDensity === 'sm' ? 10 : this.gridDensity === 'lg' ? 16 : 14;
    const scrollContainer = document.querySelector(
      '.contact-sheet-scroll',
    ) as HTMLElement | null;
    const availW = scrollContainer
      ? Math.max(0, scrollContainer.clientWidth - 28)
      : 0;
    const cols =
      availW > 0
        ? Math.max(1, Math.floor((availW + gap) / (minCardWidth + gap)))
        : 4;
    const cardWidth =
      availW > 0
        ? Math.max(100, (availW - gap * (cols - 1)) / cols)
        : minCardWidth;
    const rowHeight = Math.round((cardWidth * 2) / 3 + 46 + gap);
    const totalRows = Math.ceil(total / cols);

    if (scrollContainer && scrollContainer.clientHeight > 0 && availW > 0) {
      const startRow = Math.max(
        0,
        Math.floor(scrollContainer.scrollTop / rowHeight) - 2,
      );
      const visibleRowCount =
        Math.ceil(scrollContainer.clientHeight / rowHeight) + 5;
      const endRow = Math.min(totalRows, startRow + visibleRowCount);
      return { startRow, endRow, cols, totalRows, rowHeight };
    }

    const fallbackCount = Math.min(total, FALLBACK_MAX_RENDER_TILES);
    const endRow = Math.ceil(fallbackCount / cols);
    return { startRow: 0, endRow, cols, totalRows, rowHeight };
  }

  private renderVisibleWindow(): void {
    const gridEl = document.getElementById('contact-sheet-grid');
    const emptyEl = document.getElementById('grid-empty-state');
    if (!gridEl) return;

    const visibleItems = this.cachedVisibleItems;
    if (visibleItems.length === 0) {
      for (const prevIdx of this.mountedIndices) {
        this.delegate.onCancelThumbnail?.(prevIdx);
      }
      this.mountedIndices.clear();
      this.renderedWindow = null;
      gridEl.innerHTML = '';
      gridEl.style.paddingTop = '0px';
      gridEl.style.paddingBottom = '0px';
      gridEl.style.gridTemplateColumns = '';
      emptyEl?.classList.remove('hidden');
      this.syncGridSelectionClasses();
      return;
    }
    emptyEl?.classList.add('hidden');

    const win = this.computeGridWindow(visibleItems.length);
    this.renderedWindow = win;

    const startIdx = win.startRow * win.cols;
    const endIdx = Math.min(visibleItems.length, win.endRow * win.cols);
    const nextMounted = new Set<number>();

    const scrollContainer = document.querySelector(
      '.contact-sheet-scroll',
    ) as HTMLElement | null;
    const hasMeasuredWidth =
      scrollContainer !== null && scrollContainer.clientWidth > 28;
    gridEl.style.gridTemplateColumns = hasMeasuredWidth
      ? `repeat(${win.cols}, minmax(0, 1fr))`
      : '';
    gridEl.style.paddingTop = `${win.startRow * win.rowHeight}px`;
    gridEl.style.paddingBottom = `${Math.max(0, win.totalRows - win.endRow) * win.rowHeight}px`;

    const isManualAlbum =
      typeof this.currentScope === 'object' &&
      'ManualAlbum' in this.currentScope;
    const activePath = this.session.active_path();
    const selectedSet = new Set(this.session.selected_paths() as string[]);

    const fragment = document.createDocumentFragment();
    const pendingThumbs: number[] = [];

    for (let visiblePos = startIdx; visiblePos < endIdx; visiblePos++) {
      const item = visibleItems[visiblePos];
      const idx = this.resolveItemIndex(item.path);
      if (idx === undefined) continue;

      nextMounted.add(idx);
      const tile = this.buildGridTile(
        item,
        idx,
        visiblePos,
        isManualAlbum,
        item.path === activePath,
        selectedSet.has(item.path),
      );
      fragment.appendChild(tile);

      if (!this.delegate.getThumbnailUrl(idx)) {
        pendingThumbs.push(idx);
      }
    }

    for (const prevIdx of this.mountedIndices) {
      if (!nextMounted.has(prevIdx)) {
        this.delegate.onCancelThumbnail?.(prevIdx);
      }
    }
    this.mountedIndices = nextMounted;

    gridEl.innerHTML = '';
    gridEl.appendChild(fragment);
    this.syncGridSelectionClasses();

    // Enqueue visible uncached thumbnails top-to-bottom left-to-right
    for (const idx of pendingThumbs) {
      this.delegate.onRequestThumbnail(idx, false);
    }
  }

  private buildGridTile(
    item: LibraryPhotoItem,
    idx: number,
    visiblePos: number,
    isManualAlbum: boolean,
    isActive: boolean,
    isSelected: boolean,
  ): HTMLElement {
    const tile = document.createElement('div');
    tile.id = `grid-tile-${idx}`;
    tile.className = 'grid-tile';
    tile.dataset.idx = String(idx);
    tile.dataset.path = item.path;
    tile.tabIndex = 0;
    tile.draggable = true;
    tile.setAttribute('role', 'gridcell');
    tile.setAttribute('aria-label', item.file_name);

    if (isActive) tile.classList.add('active');
    if (isSelected) tile.classList.add('selected');

    const thumbBox = document.createElement('div');
    thumbBox.className = 'grid-tile-thumb';

    const cachedUrl = this.delegate.getThumbnailUrl(idx);
    if (cachedUrl) {
      const img = document.createElement('img');
      img.className = 'grid-tile-img';
      img.src = cachedUrl;
      img.alt = item.file_name;
      thumbBox.appendChild(img);
    } else {
      const placeholder = document.createElement('div');
      placeholder.className = 'grid-tile-placeholder';
      placeholder.textContent = item.is_raw ? 'RAW' : 'IMG';
      thumbBox.appendChild(placeholder);
    }

    if (item.is_raw) {
      const rawBadge = document.createElement('span');
      rawBadge.className = 'grid-badge-raw';
      rawBadge.textContent = 'RAW';
      thumbBox.appendChild(rawBadge);
    }

    if (isManualAlbum) {
      const seqBadge = document.createElement('span');
      seqBadge.className = 'grid-badge-sequence';
      seqBadge.textContent = `#${visiblePos + 1}`;
      thumbBox.appendChild(seqBadge);
    }

    this.syncTileBadges(thumbBox, item);

    const footer = document.createElement('div');
    footer.className = 'grid-tile-footer';
    const nameSpan = document.createElement('span');
    nameSpan.className = 'grid-tile-name';
    nameSpan.textContent = item.file_name;
    footer.appendChild(nameSpan);

    const camSpan = document.createElement('span');
    camSpan.className = 'grid-tile-meta';
    const camDisplay = formatCameraDisplayName(
      item.camera_make,
      item.camera_model,
    );
    camSpan.textContent = camDisplay ?? '';
    camSpan.classList.toggle('hidden', !camDisplay);
    footer.appendChild(camSpan);

    tile.appendChild(thumbBox);
    tile.appendChild(footer);

    const ori = this.delegate.getCardOrientation(idx);
    if (ori) {
      this.applyTileOrientation(tile, ori.rotation, ori.flipH, ori.flipV);
    }

    tile.addEventListener('click', (e: MouseEvent) => {
      if (e.metaKey || e.ctrlKey) {
        this.session.toggle_select(item.path);
        this.syncGridSelectionClasses();
      } else if (e.shiftKey) {
        this.session.select_range_to(item.path);
        this.syncGridSelectionClasses();
      } else {
        this.session.select_single(item.path);
        this.syncGridSelectionClasses();
        this.delegate.onSelectPhoto(idx);
      }
    });

    tile.addEventListener('dblclick', () => {
      this.session.select_single(item.path);
      this.syncGridSelectionClasses();
      this.delegate.onOpenLoupe(idx);
    });

    tile.addEventListener('dragstart', (e: DragEvent) => {
      const selected = this.session.selected_paths() as string[];
      this.dragMovingPaths = selected.includes(item.path)
        ? selected
        : [item.path];
      e.dataTransfer?.setData('text/plain', item.path);
    });

    tile.addEventListener('dragover', (e: DragEvent) => {
      if (!isManualAlbum) return;
      e.preventDefault();
      tile.classList.add('drag-over');
    });

    tile.addEventListener('dragleave', () => {
      tile.classList.remove('drag-over');
    });

    tile.addEventListener('drop', (e: DragEvent) => {
      tile.classList.remove('drag-over');
      if (!isManualAlbum || this.dragMovingPaths.length === 0) return;
      e.preventDefault();
      const moving = [...this.dragMovingPaths];
      this.dragMovingPaths = [];
      this.reorderActiveManualAlbum(moving, visiblePos);
    });

    return tile;
  }

  private syncTileBadges(thumbBox: Element, item: LibraryPhotoItem): void {
    let modBadge = thumbBox.querySelector('.grid-badge-modified');
    if (item.has_edits) {
      if (!modBadge) {
        modBadge = document.createElement('span');
        modBadge.className = 'grid-badge-modified';
        modBadge.textContent = '●';
        thumbBox.appendChild(modBadge);
      }
    } else {
      modBadge?.remove();
    }

    let starBadge = thumbBox.querySelector('.grid-badge-rating');
    if (item.rating > 0) {
      if (!starBadge) {
        starBadge = document.createElement('span');
        starBadge.className = 'grid-badge-rating';
        thumbBox.appendChild(starBadge);
      }
      starBadge.textContent = '★'.repeat(item.rating);
    } else {
      starBadge?.remove();
    }

    let flagBadge = thumbBox.querySelector('.grid-badge-flag');
    if (item.status === 'pick' || item.status === 'reject') {
      if (!flagBadge) {
        flagBadge = document.createElement('span');
        thumbBox.appendChild(flagBadge);
      }
      flagBadge.className = `grid-badge-flag ${item.status}`;
      flagBadge.textContent = item.status.toUpperCase();
    } else {
      flagBadge?.remove();
    }
  }

  private patchMountedTileMetadata(idx: number, item: LibraryPhotoItem): void {
    const tile = document.getElementById(`grid-tile-${idx}`);
    if (!tile) return;

    const thumbBox = tile.querySelector('.grid-tile-thumb');
    if (thumbBox) {
      this.syncTileBadges(thumbBox, item);
    }

    const camSpan = tile.querySelector('.grid-tile-meta');
    if (camSpan) {
      const camDisplay = formatCameraDisplayName(
        item.camera_make,
        item.camera_model,
      );
      camSpan.textContent = camDisplay ?? '';
      camSpan.classList.toggle('hidden', !camDisplay);
    }
  }

  private applyTileOrientation(
    tile: HTMLElement,
    rotation: number,
    flipH: boolean,
    flipV: boolean,
  ): void {
    const img = tile.querySelector('.grid-tile-img') as HTMLImageElement | null;
    if (!img) return;
    const rot = ((rotation % 360) + 360) % 360;
    const transforms: string[] = [];
    if (rot !== 0) transforms.push(`rotate(${rot}deg)`);
    if (rot === 90 || rot === 270) transforms.push('scale(0.6667)');
    if (flipH) transforms.push('scaleX(-1)');
    if (flipV) transforms.push('scaleY(-1)');
    img.style.transform = transforms.length > 0 ? transforms.join(' ') : 'none';
  }

  private syncGridSelectionClasses(): void {
    const active = this.session.active_path();
    const selected = new Set(this.session.selected_paths() as string[]);

    document.querySelectorAll<HTMLElement>('.grid-tile').forEach((tile) => {
      const path = tile.dataset.path;
      if (!path) return;
      tile.classList.toggle('active', path === active);
      tile.classList.toggle('selected', selected.has(path));
      tile.setAttribute('aria-selected', String(selected.has(path)));
    });

    const batchBar = document.getElementById('grid-batch-bar');
    const countEl = document.getElementById('grid-selection-count');
    if (batchBar) {
      batchBar.classList.toggle('hidden', selected.size === 0);
    }
    if (countEl) {
      countEl.textContent = `${selected.size} selected`;
    }
  }

  private computeGridColumns(): number {
    if (this.renderedWindow && this.renderedWindow.cols > 0) {
      return this.renderedWindow.cols;
    }
    const gridEl = document.getElementById('contact-sheet-grid');
    if (!gridEl) return 4;
    const tiles = gridEl.querySelectorAll<HTMLElement>('.grid-tile');
    if (tiles.length < 2) return 1;
    const firstTop = tiles[0].offsetTop;
    let cols = 0;
    for (const tile of tiles) {
      if (tile.offsetTop !== firstTop) break;
      cols++;
    }
    if (cols > 0) return cols;
    if (this.gridDensity === 'sm') return 6;
    if (this.gridDensity === 'lg') return 3;
    return 4;
  }

  public getCurrentScopeKey(): string {
    return getScopeKey(this.currentScope);
  }

  public dispose(): void {
    if (this.pendingMetadataTimer !== null) {
      clearTimeout(this.pendingMetadataTimer);
      this.pendingMetadataTimer = null;
    }
    if (
      this.scrollRafId !== null &&
      typeof cancelAnimationFrame === 'function'
    ) {
      cancelAnimationFrame(this.scrollRafId);
      this.scrollRafId = null;
    }
    this.resizeObserver?.disconnect();
    this.resizeObserver = null;
    for (const fn of this.cleanupFns) {
      fn();
    }
    this.cleanupFns = [];
    this.mountedIndices.clear();
    this.renderedWindow = null;
    this.isBound = false;
    this.session.free();
  }
}
