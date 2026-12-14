import { CropController } from './CropController';
import { CanvasViewportController } from './controllers/CanvasViewportController';
import { ComparisonSliderController } from './controllers/ComparisonSliderController';
import { EmulsionShowcaseController } from './controllers/EmulsionShowcaseController';
import {
  type DiscoveredPhotoMetadata,
  FilmstripController,
} from './controllers/FilmstripController';
import { InspectorSyncController } from './controllers/InspectorSyncController';
import { KeyboardShortcutController } from './controllers/KeyboardShortcutController';
import { LibraryGridController } from './controllers/LibraryGridController';
import { MobileChromeController } from './controllers/MobileChromeController';
import { PageNavController } from './controllers/PageNavController';
import { type ExportExecutionOptions, ExportModal } from './ExportModal';
import { FolderIntake, type PhotoFileEntry } from './FolderIntake';
import { HistogramWidget } from './HistogramWidget';
import { ParityModal } from './parity/ParityModal';
import {
  PhotoLoaderService,
  type PhotoRecord,
} from './services/PhotoLoaderService';
import {
  loadSamplePhoto,
  loadSampleShoot,
} from './services/SamplePhotosService';
import { ToneCurveWidget } from './ToneCurveWidget';
import { isDebugMode } from './utils/debug';
import { getDefaultEdits, hasModifications } from './utils/edits';
import { decodeExifOrientation } from './utils/exifReader';
import {
  formatCameraDisplayName,
  updateMetadataHeaderElements,
} from './utils/metadataHeader';
import {
  type AutoAdjustmentsResult,
  type EditSettingsPayload,
  type ImageMetadata,
  type LensCorrectionCoefficients,
  WasmBridge,
  type XmpPayload,
} from './WasmBridge';
import { WebGLRenderer } from './WebGLRenderer';

class DarkroomApp {
  private bridge!: WasmBridge;
  private renderer!: WebGLRenderer;
  private loaderService!: PhotoLoaderService;
  private curveWidget!: ToneCurveWidget;
  private histogramWidget!: HistogramWidget;
  private histogramDebounceTimer: ReturnType<typeof setTimeout> | null = null;
  private parityModal: ParityModal | null = null;
  private exportModal: ExportModal = new ExportModal();
  private cropController!: CropController;
  private asShotTemperature: number = 5500.0;
  private asShotTint: number = 0.0;

  // Controllers
  private viewportController!: CanvasViewportController;
  private keyboardController!: KeyboardShortcutController;
  private inspectorController!: InspectorSyncController;
  private filmstripController!: FilmstripController;
  private libraryGridController!: LibraryGridController;
  private mobileChromeController!: MobileChromeController;
  private pageNavController!: PageNavController;

  // Active Photo State
  private edits: EditSettingsPayload = getDefaultEdits();
  private isOriginalPeek: boolean = false;
  private isCropActive: boolean = false;
  private isLoadingSamples: boolean = false;
  private isOpeningFolder: boolean = false;
  private currentMetadata: Partial<ImageMetadata> = {};
  public currentLensCoefficients: LensCorrectionCoefficients | null = null;
  private currentRating: number = 0;
  private currentStatus: string = 'Unflagged';

  // Selection Pipeline & Active Frame Buffers
  private selectRequestId: number = 0;
  private selectDebounceTimer: ReturnType<typeof setTimeout> | null = null;
  private activeLinearData: Uint16Array | null = null;
  private activeLinearW: number = 0;
  private activeLinearH: number = 0;
  private activeSourceImage: CanvasImageSource | null = null;
  private activeSourceW: number = 0;
  private activeSourceH: number = 0;
  private lastCameraSelectSignature: string = '';
  private pendingCameraSelectRefresh: {
    totalCount: number;
    cameraCounts: Array<{ cameraName: string; count: number }>;
  } | null = null;

  private elements: Record<string, HTMLElement> = {};

  public async init() {
    console.log('[App] Starting First Proof Web Darkroom Engine...');
    this.cacheElements();

    // 1. Init WASM (256MB scratchpad capacity for 50MP+ 16-bit linear RAW frames)
    try {
      this.bridge = await WasmBridge.init(256);
      this.loaderService = new PhotoLoaderService(this.bridge);
      // Load bundled Lensfun database asynchronously (CC-BY-SA 3.0)
      fetch('/lensfun.json')
        .then((res) => {
          if (!res.ok) throw new Error(`HTTP ${res.status}`);
          return res.text();
        })
        .then((jsonStr) => {
          const ok = this.bridge.loadLensfunDatabase(jsonStr);
          console.log('[App] Lensfun database loaded:', ok);
          this.recomputeCurrentLensCoefficients();
        })
        .catch((err) => {
          console.warn('[App] Could not load lensfun.json database:', err);
        });
    } catch (err) {
      console.error('[App] Failed to initialize WASM scratchpad:', err);
      alert(
        'Failed to initialize WebAssembly core engine. Check browser console.',
      );
      return;
    }

    // 2. Init WebGL Renderer
    const canvas = document.getElementById(
      'darkroom-canvas',
    ) as HTMLCanvasElement;
    canvas.width = 1920;
    canvas.height = 1080;
    this.renderer = new WebGLRenderer(canvas);

    // Parity Modal (Mechanical Parity Audit) - lazy in production, eager only in debug mode
    if (isDebugMode()) {
      this.getParityModal();
    }

    // 3. Init Export Modal
    this.exportModal.init((photos, options, onProgress) =>
      this.handleExport(photos, options, onProgress),
    );

    // 4. Init Tone Curve Widget
    const curveCanvas = document.getElementById(
      'curve-canvas',
    ) as HTMLCanvasElement;
    this.curveWidget = new ToneCurveWidget(curveCanvas, () =>
      this.onCurveChange(true),
    );
    const initialLut = this.bridge.evaluateCurves(this.edits.curves);
    this.renderer.updateToneCurvesLut(initialLut);

    // 5. Init Interactive Crop Controller
    this.cropController = new CropController('crop-overlay', {
      onCropUpdate: (crop) => {
        this.edits.crop_left = crop.left;
        this.edits.crop_top = crop.top;
        this.edits.crop_right = crop.right;
        this.edits.crop_bottom = crop.bottom;
        this.renderCanvas();
      },
      onStraightenUpdate: (angle) => {
        this.edits.crop_angle = angle;
        this.renderCanvas();
      },
      onStraightenEnd: () => {
        this.autoSaveSidecar();
      },
      onDone: () => {
        this.toggleCropMode(false);
      },
      onCancel: () => {
        this.toggleCropMode(false);
      },
    });

    // 6. Init Viewport & Navigation Controllers
    if (!isDebugMode()) {
      const btnParity = document.getElementById('btn-parity-audit');
      if (btnParity) btnParity.style.display = 'none';
    } else {
      document.getElementById('menu-parity-audit')?.classList.remove('hidden');
    }

    const canvasWrapper = document.getElementById(
      'canvas-wrapper',
    ) as HTMLElement;
    const zoomBadge = document.getElementById('zoom-badge');
    this.viewportController = new CanvasViewportController(
      canvas,
      canvasWrapper,
      zoomBadge,
      {
        onRender: () => this.renderCanvas(),
        onUpdateCropOverlay: () => {
          if (this.isCropActive) this.updateCropOverlayPosition();
        },
        onSampleEyedropper: (mode, r, g, b) =>
          this.handleSampleEyedropper(mode, r, g, b),
        onNavigate: (dir) => {
          if (dir === 1) this.filmstripController.selectNext();
          else this.filmstripController.selectPrevious();
        },
        isCropActive: () => this.isCropActive,
        getEdits: () => this.edits,
        getImageDimensions: () => ({
          width: this.activeLinearW || this.activeSourceW || 1920,
          height: this.activeLinearH || this.activeSourceH || 1080,
          rawWidth: this.currentMetadata?.raw_width,
          rawHeight: this.currentMetadata?.raw_height,
        }),
      },
    );
    this.viewportController.bind();

    // 7. Init Filmstrip Controller
    const filmstripScroll = document.getElementById(
      'filmstrip-scroll',
    ) as HTMLElement;
    const filmstripCount = document.getElementById('filmstrip-count');
    const emptyState = document.getElementById('empty-state');

    this.filmstripController = new FilmstripController(
      filmstripScroll,
      filmstripCount,
      emptyState,
      this.bridge,
      this.loaderService,
      {
        onSelectPhoto: (idx, centerFilmstrip, keepMultiSelection) => {
          this.selectPhoto(idx, centerFilmstrip, keepMultiSelection);
        },
        onClearSelection: () => {
          this.clearActivePhotoDisplay();
        },
        onFilterStateChanged: (_visibleCount, totalCount, cameraCounts) => {
          this.syncFilmstripFilterUI(totalCount, cameraCounts);
        },
        onThumbnailReady: (idx, previewUrl) => {
          this.libraryGridController.notifyThumbnailReady(idx, previewUrl);
        },
        onPhotoMetadataDiscovered: (idx, info: DiscoveredPhotoMetadata) => {
          const entry = this.filmstripController.getEntries()[idx];
          if (entry) {
            this.libraryGridController.updatePhotoMetadata(
              entry.relativePath ?? entry.name,
              info,
              false,
            );
          }
        },
      },
    );

    // 7b. Init Story 5.7 Contact Sheet Grid & Library Drawer Controller
    this.libraryGridController = new LibraryGridController({
      getThumbnailUrl: (idx) => this.filmstripController.getThumbnailUrl(idx),
      getCardOrientation: (idx) =>
        this.filmstripController.getCardOrientation(idx),
      onRequestThumbnail: (idx, prioritizeFront) =>
        this.filmstripController.requestThumbnail(idx, prioritizeFront),
      onCancelThumbnail: (idx) =>
        this.filmstripController.cancelThumbnailRequest(idx),
      onSelectPhoto: (idx) => {
        if (this.filmstripController.getActiveIndex() !== idx) {
          this.selectPhoto(idx, false, false);
        }
      },
      onOpenLoupe: (idx) => {
        this.libraryGridController.setViewMode('loupe');
        if (this.filmstripController.getActiveIndex() !== idx) {
          this.selectPhoto(idx, true, false);
        }
      },
      onViewModeChanged: (mode) => {
        if (mode === 'loupe') {
          requestAnimationFrame(() => {
            this.viewportController.updateCanvasDimensions();
            this.renderCanvas();
          });
        }
      },
      onPersistPhotoMetadata: async (idx, patch) => {
        const entry = this.filmstripController.getEntries()[idx];
        if (!entry) return;
        await this.loaderService.updatePhotoRecordPatch(entry, patch);
        if (idx === this.filmstripController.getActiveIndex()) {
          if (patch.rating !== undefined) this.currentRating = patch.rating;
          if (patch.status !== undefined) this.currentStatus = patch.status;
          this.syncRatingFlagUI();
        } else {
          const rec = this.loaderService.getPhotoRecord(entry.name);
          if (rec) {
            this.filmstripController.updateRatingFlagBadge(
              idx,
              rec.rating,
              rec.status,
            );
          }
        }
      },
      onPersistAlbumSequence: async (_albumName, updates) => {
        const entries = this.filmstripController.getEntries();
        for (const u of updates) {
          const entry = entries[u.idx];
          if (!entry) continue;
          await this.loaderService.updatePhotoRecordPatch(entry, {
            collections: u.collections,
          });
        }
      },
    });
    this.libraryGridController.bind();

    // 8. Init Keyboard Shortcut Controller
    this.keyboardController = new KeyboardShortcutController({
      onNavigate: (dir) => {
        if (dir === 1) this.filmstripController.selectNext();
        else this.filmstripController.selectPrevious();
      },
      onGridNavigate: (dir, extend) => {
        this.libraryGridController.moveSelection(dir, extend);
      },
      isGridMode: () => this.libraryGridController.getViewMode() === 'grid',
      onSetViewMode: (mode) => this.libraryGridController.setViewMode(mode),
      onToggleLibraryDrawer: () => this.libraryGridController.toggleDrawer(),
      onSelectAll: () => this.libraryGridController.selectAll(),
      onRotate: (deltaDeg) => this.rotateImage(deltaDeg),
      onToggleCrop: () => this.toggleCropMode(),
      onPeekOriginal: (active: boolean) => {
        this.isOriginalPeek = active;
        this.renderCanvas();
      },
      onTogglePixelPeep: () => this.viewportController.togglePixelPeep(),
      onToggleEyedropper: (mode) =>
        this.viewportController.toggleEyedropper(mode),
      onEnter: () => {
        if (this.libraryGridController.getViewMode() === 'grid') {
          const idx = this.filmstripController.getActiveIndex();
          if (idx >= 0) {
            this.libraryGridController.setViewMode('loupe');
          }
          return;
        }
        if (this.isCropActive) this.toggleCropMode(false);
      },
      isCropActive: () => this.isCropActive,
      onCropFlipOrientation: () => this.cropController.flipCropOrientation(),
      onEscape: () => {
        if (this.mobileChromeController?.isOverflowMenuOpen()) {
          this.mobileChromeController.closeOverflowMenu();
          return;
        }
        if (this.cropController?.isRotating) {
          this.cropController.cancelRotation();
          return;
        }
        if (this.inspectorController?.hasActiveScrub()) {
          this.inspectorController.rollbackActiveScrub();
          return;
        }
        if (this.isCropActive) {
          this.toggleCropMode(false);
          return;
        }
        if (this.viewportController.getActiveEyedropper()) {
          this.viewportController.clearEyedropper();
          return;
        }
        if (this.libraryGridController?.isDrawerOpen()) {
          this.libraryGridController.toggleDrawer(false);
          return;
        }
        if (
          this.libraryGridController?.getViewMode() === 'grid' &&
          this.libraryGridController.getSelectedPaths().length > 1
        ) {
          this.libraryGridController.clearSelection();
          return;
        }
        const metadataSidebar = document.getElementById('metadata-sidebar');
        if (metadataSidebar && !metadataSidebar.classList.contains('hidden')) {
          this.toggleMetadataPanel(false);
          return;
        }
        const activeEl = document.activeElement;
        if (
          activeEl instanceof HTMLElement &&
          ['SELECT', 'INPUT', 'TEXTAREA'].includes(activeEl.tagName)
        ) {
          activeEl.blur();
        }
      },
      onSelectTab: (tab) => this.selectInspectorTab(tab),
      onResetAllEdits: () => this.resetAllEdits(),
      onApplyAutoTone: () => this.applyAutoTone(),
      onOpenExportModal: () => this.openExportModal(),
      onToggleMetadata: () => this.toggleMetadataPanel(),
      onToggleClippingOverlay: () => {
        this.renderer.clippingOverlayActive =
          !this.renderer.clippingOverlayActive;
        this.renderCanvas();
      },
      onToggleHistogram: () => {
        this.histogramWidget?.toggleCollapse();
      },
      onSetRating: (rating) => this.applyRatingFromInput(rating),
      onTogglePick: () => this.toggleFlagFromInput('Pick'),
      onToggleReject: () => this.toggleFlagFromInput('Reject'),
      onUnflag: () => this.applyStatusFromInput('Unflagged'),
    });
    this.keyboardController.bind();

    // 9. Init Inspector Sync Controller
    this.inspectorController = new InspectorSyncController({
      getEdits: () => this.edits,
      renderCanvas: () => this.renderCanvas(),
      autoSaveSidecar: () => this.autoSaveSidecar(),
      isCurrentPhotoRaw: () => this.isCurrentPhotoRaw(),
      getDefaultEdits: () => getDefaultEdits(this.isCurrentPhotoRaw()),
      getCurveWidget: () => this.curveWidget,
      getRating: () => this.currentRating,
      getStatus: () => this.currentStatus,
      getActiveIndex: () => this.filmstripController.getActiveIndex(),
      updateRatingFlagBadge: (idx, rating, status) => {
        this.filmstripController.updateRatingFlagBadge(idx, rating, status);
      },
      onResetAllEdits: () => this.resetAllEdits(),
      scheduleHistogramUpdate: () => this.scheduleHistogramUpdate(),
    });
    this.inspectorController.bind();

    // 9b. Init Sensitometric EV Zone Histogram HUD (Story 3.25)
    const histRoot = document.getElementById('histogram-root');
    if (histRoot) {
      const isMobileViewport =
        typeof window.matchMedia === 'function' &&
        window.matchMedia(
          '(max-width: 768px), (max-width: 960px) and (max-height: 540px) and (orientation: landscape)',
        ).matches;
      this.histogramWidget = new HistogramWidget(histRoot, {
        initialCollapsed: isMobileViewport,
        onToggleClippingOverlay: () => {
          this.renderer.clippingOverlayActive =
            !this.renderer.clippingOverlayActive;
          this.renderCanvas();
        },
        onToggleCollapse: (collapsed) => {
          if (!collapsed) {
            this.scheduleHistogramUpdate();
          }
        },
      });
    }

    // 10. Bind UI Controls
    this.mobileChromeController = new MobileChromeController({
      onOriginalPeekChange: (active) => {
        if (this.filmstripController.getActiveIndex() < 0) {
          this.isOriginalPeek = false;
          this.updatePeekBadge();
          return;
        }
        this.isOriginalPeek = active;
        this.renderCanvas();
      },
      onLoadSampleShoot: () => this.handleLoadSampleShoot(),
      onToggleMetadata: () => this.toggleMetadataPanel(),
      onToggleLibraryDrawer: () => this.libraryGridController.toggleDrawer(),
      onToggleViewMode: () => this.libraryGridController.toggleViewMode(),
      onRotate: (deg) => this.rotateImage(deg),
      onOpenParityAudit: () => this.getParityModal().show(),
    });
    this.mobileChromeController.bind();

    this.bindEvents();
    this.syncRatingFlagUI();

    // 10b. Check for full folder access (File System Access API) for sidecar persistence
    const hasFullFolderAccess = 'showDirectoryPicker' in window;
    const accessHint = document.getElementById('browser-folder-access-hint');
    if (accessHint) {
      accessHint.classList.toggle('hidden', hasFullFolderAccess);
    }
    const storageBadge = document.getElementById('browser-storage-badge');
    if (storageBadge) {
      storageBadge.classList.toggle('hidden', hasFullFolderAccess);
    }

    // 11. Restore recent shoot folder memory from IndexedDB across browser restarts
    FolderIntake.getRecentDirHandle().then((recent) => {
      if (recent) {
        const emptyActions = document.querySelector('.empty-actions');
        if (emptyActions && !document.getElementById('btn-reopen-recent')) {
          const btnRecent = document.createElement('button');
          btnRecent.id = 'btn-reopen-recent';
          btnRecent.className = 'btn btn-secondary btn-lg';
          btnRecent.style.marginLeft = '0.6rem';
          btnRecent.innerHTML = `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/></svg> Re-open ${recent.name}`;
          btnRecent.addEventListener('click', async () => {
            if (this.isOpeningFolder) return;
            this.isOpeningFolder = true;
            const spinner = this.elements['developing-spinner'];
            const spinnerText = spinner?.querySelector('.spinner-text');
            if (spinnerText) {
              spinnerText.textContent = `Scanning ${recent.name}...`;
            }
            spinner?.classList.remove('hidden');

            try {
              const entries = await FolderIntake.processDirectoryHandle(
                recent.dirHandle,
                (foundCount, folderName) => {
                  if (spinnerText) {
                    spinnerText.textContent = `Scanning ${folderName} (${foundCount} photos)...`;
                  }
                },
              );
              if (entries.length > 0) {
                FolderIntake.saveRecentDirHandle(recent.dirHandle);
                let initialName: string | null = null;
                try {
                  initialName = localStorage.getItem('fp_recent_photo_name');
                } catch (_) {}
                this.loadEntries(entries, initialName);
              } else {
                spinner?.classList.add('hidden');
              }
            } catch (err) {
              console.error('[FolderIntake] Re-open failed:', err);
              spinner?.classList.add('hidden');
              alert(
                `Could not open folder "${recent.name}": ${(err as Error).message}`,
              );
            } finally {
              this.isOpeningFolder = false;
            }
          });
          emptyActions.appendChild(btnRecent);
        }
      }
    });

    // 12. Init Comparison Slider, Emulsion Showcase & Page Navigation Controllers
    new ComparisonSliderController();
    new EmulsionShowcaseController();
    this.pageNavController = new PageNavController((mode) => {
      if (mode === 'darkroom') {
        this.renderCanvas();
      } else {
        this.mobileChromeController?.closeOverflowMenu();
        this.mobileChromeController?.cancelPeek();
      }
    });

    console.log('[App] Ready for photographic intake.');
  }

  public isCurrentPhotoRaw(): boolean {
    const entry = this.filmstripController.getActiveEntry();
    if (!entry) return false;
    return FolderIntake.isRawExtension(entry.name);
  }

  private cacheElements() {
    const ids = [
      'btn-open-folder',
      'btn-open-photos',
      'file-input-fallback',
      'file-input-photos',
      'btn-original-peek',
      'btn-export-proof',
      'btn-parity-audit',
      'btn-shortcuts',
      'btn-sample-photos',
      'btn-hero-sample-shoot',
      'empty-state',
      'btn-empty-open',
      'btn-empty-open-photos',
      'btn-empty-sample-shoot',
      'developing-spinner',
      'filmstrip-count',
      'filmstrip-scroll',
      'filmstrip-filter-controls',
      'btn-filter-all-formats',
      'btn-filter-raw-only',
      'select-filter-camera',
      'meta-filename',
      'meta-dimensions',
      'meta-camera',
      'meta-iso',
      'meta-aperture',
      'meta-shutter',
      'meta-format-badge',
      'meta-full-camera',
      'meta-lens',
      'meta-focal-length',
      'meta-exposure-summary',
      'meta-sensor-res',
      'meta-date-taken',
      'meta-sidecar-status',
      'btn-reset-all',
      'btn-pick',
      'btn-reject',
      'modal-shortcuts',
      'btn-close-modal',
      'select-wb-preset',
      'btn-wb-eyedropper',
      'btn-white-point-picker',
      'btn-black-point-picker',
      'select-emulsion',
      'select-emulsion-grain-mode',
      'select-print-media',
      'select-enlarger-filter',
      'row-enlarger-filter',
      'row-emulsion-exp',
      'row-grain-scale',
      'section-print-media-sliders',
      'btn-reset-curve',
      'btn-auto-tone',
      'meta-input-title',
      'meta-input-caption',
      'meta-input-creator',
      'meta-input-keywords',
      'btn-crop-tool',
      'btn-toggle-metadata',
      'btn-rotate-ccw',
      'btn-rotate-cw',
      'zoom-badge',
      'peek-badge',
    ];
    for (const id of ids) {
      const el = document.getElementById(id);
      if (el) this.elements[id] = el;
    }
  }

  private handleSampleEyedropper(
    mode: 'wb' | 'white' | 'black',
    r: number,
    g: number,
    b: number,
  ) {
    if (mode === 'wb') {
      if (r > 0 && g > 0 && b > 0) {
        // Convert display sRGB sample back to linear color space
        const toLinear = (c: number) =>
          c > 0.04045 ? ((c + 0.055) / 1.055) ** 2.4 : c / 12.92;
        const rLin = toLinear(r);
        const gLin = toLinear(g);
        const bLin = toLinear(b);
        const wb = this.bridge.calculateWhiteBalanceFromSample(
          rLin,
          gLin,
          bLin,
        );
        if (wb) {
          this.edits.temperature = wb.temperature;
          this.edits.tint = wb.tint;
          if (this.elements['select-wb-preset']) {
            (this.elements['select-wb-preset'] as HTMLSelectElement).value =
              'Custom';
          }
        }
      }
    } else if (mode === 'white') {
      const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
      const shift = Math.round(
        Math.min(Math.max((1.0 - lum) * 100, -100), 100),
      );
      this.edits.whites = shift;
    } else if (mode === 'black') {
      const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
      const shift = Math.round(Math.min(Math.max(-lum * 100, -100), 100));
      this.edits.blacks = shift;
    }

    this.inspectorController.syncSliderUI();
    this.renderCanvas();
    this.autoSaveSidecar();
  }

  private bindEvents() {
    const handleOpenFolder = async () => {
      if (this.isOpeningFolder) return;
      if ('showDirectoryPicker' in window) {
        this.isOpeningFolder = true;
        const spinner = this.elements['developing-spinner'];
        const spinnerText = spinner?.querySelector('.spinner-text');
        let scanStarted = false;
        try {
          const res = await FolderIntake.openDirectoryPicker(
            (foundCount, folderName) => {
              if (!scanStarted) {
                scanStarted = true;
                spinner?.classList.remove('hidden');
              }
              if (spinnerText) {
                spinnerText.textContent =
                  foundCount > 0
                    ? `Scanning ${folderName} (${foundCount} photos)...`
                    : `Scanning ${folderName}...`;
              }
            },
          );
          if (res.entries.length > 0) {
            if (res.dirHandle) {
              FolderIntake.saveRecentDirHandle(res.dirHandle);
            }
            this.loadEntries(res.entries);
            return;
          }
          spinner?.classList.add('hidden');
          if (res.dirHandle || res.cancelled) return;
        } catch (err) {
          spinner?.classList.add('hidden');
          console.warn('[FolderIntake] openDirectoryPicker error:', err);
        } finally {
          this.isOpeningFolder = false;
        }
      }

      const fallbackEl = this.elements[
        'file-input-fallback'
      ] as HTMLInputElement;
      if (fallbackEl) {
        fallbackEl.value = '';
        fallbackEl.click();
      }
    };

    this.elements['btn-open-folder']?.addEventListener(
      'click',
      handleOpenFolder,
    );
    this.elements['btn-empty-open']?.addEventListener(
      'click',
      handleOpenFolder,
    );

    (
      this.elements['file-input-fallback'] as HTMLInputElement
    )?.addEventListener('change', (e: Event) => {
      const target = e.target as HTMLInputElement;
      if (target.files && target.files.length > 0) {
        const entries = FolderIntake.processFileList(target.files);
        this.loadEntries(entries);
      }
    });

    const handleOpenPhotos = () => {
      const photosEl = this.elements['file-input-photos'] as HTMLInputElement;
      if (photosEl) {
        photosEl.value = '';
        photosEl.click();
      }
    };

    this.elements['btn-open-photos']?.addEventListener(
      'click',
      handleOpenPhotos,
    );
    this.elements['btn-empty-open-photos']?.addEventListener(
      'click',
      handleOpenPhotos,
    );

    (this.elements['file-input-photos'] as HTMLInputElement)?.addEventListener(
      'change',
      (e: Event) => {
        const target = e.target as HTMLInputElement;
        if (target.files && target.files.length > 0) {
          const entries = FolderIntake.processFileList(target.files);
          if (entries.length > 0) {
            this.loadEntries(entries);
          }
        }
      },
    );

    const handleSamples = () => {
      this.handleLoadSampleShoot();
    };

    this.elements['btn-hero-sample-shoot']?.addEventListener(
      'click',
      handleSamples,
    );
    this.elements['btn-sample-photos']?.addEventListener(
      'click',
      handleSamples,
    );
    this.elements['btn-empty-sample-shoot']?.addEventListener(
      'click',
      handleSamples,
    );
    document
      .querySelectorAll<HTMLElement>('[data-action="load-sample-shoot"]')
      .forEach((btn) => {
        btn.addEventListener('click', () => {
          const filename = btn.getAttribute('data-sample-photo') || undefined;
          const initialTab = btn.getAttribute('data-initial-tab') || undefined;
          this.handleLoadSampleShoot({ filename, initialTab });
        });
      });

    // Export Photo Modal
    this.elements['btn-export-proof'].addEventListener('click', () =>
      this.openExportModal(),
    );

    // Mechanical Parity Audit Modal
    this.elements['btn-parity-audit']?.addEventListener('click', () =>
      this.getParityModal().show(),
    );

    // Shortcuts Modal
    const modal = this.elements['modal-shortcuts'] as HTMLDialogElement;
    this.elements['btn-shortcuts'].addEventListener('click', () =>
      modal.showModal(),
    );
    this.elements['btn-close-modal'].addEventListener('click', () =>
      modal.close(),
    );

    // Rating & Flag Toolbar
    const starBtns = document.querySelectorAll('.star-btn');
    starBtns.forEach((btn) => {
      btn.addEventListener('click', (e) => {
        const star = parseInt(
          (e.target as HTMLElement).getAttribute('data-star') || '0',
          10,
        );
        const nextStar = this.currentRating === star ? 0 : star;
        this.applyRatingFromInput(nextStar);
      });
    });

    this.elements['btn-pick'].addEventListener('click', () => {
      this.toggleFlagFromInput('Pick');
    });

    this.elements['btn-reject'].addEventListener('click', () => {
      this.toggleFlagFromInput('Reject');
    });

    // Header Crop, Metadata & Rotation Tools
    this.elements['btn-crop-tool']?.addEventListener('click', () =>
      this.toggleCropMode(),
    );
    this.elements['btn-toggle-metadata']?.addEventListener('click', () =>
      this.toggleMetadataPanel(),
    );
    document
      .getElementById('btn-close-metadata')
      ?.addEventListener('click', () => this.toggleMetadataPanel(false));
    document
      .getElementById('metadata-backdrop')
      ?.addEventListener('click', () => this.toggleMetadataPanel(false));
    this.elements['btn-rotate-ccw']?.addEventListener('click', () =>
      this.rotateImage(-90),
    );
    this.elements['btn-rotate-cw']?.addEventListener('click', () =>
      this.rotateImage(90),
    );

    // Filmstrip Hardware & Format Filters (Story 5.3)
    this.elements['btn-filter-all-formats']?.addEventListener('click', () => {
      this.filmstripController.setRawOnlyFilter(false);
    });
    this.elements['btn-filter-raw-only']?.addEventListener('click', () => {
      this.filmstripController.setRawOnlyFilter(true);
    });
    this.elements['select-filter-camera']?.addEventListener('change', (e) => {
      const val = (e.target as HTMLSelectElement).value;
      this.filmstripController.setCameraFilter(val || null);
    });
    this.elements['select-filter-camera']?.addEventListener('blur', () => {
      if (this.pendingCameraSelectRefresh) {
        const pending = this.pendingCameraSelectRefresh;
        this.pendingCameraSelectRefresh = null;
        this.syncFilmstripFilterUI(pending.totalCount, pending.cameraCounts);
      }
    });

    // Auto Tone Button
    this.elements['btn-auto-tone']?.addEventListener('click', () =>
      this.applyAutoTone(),
    );

    // Light Source Presets
    this.elements['select-wb-preset']?.addEventListener('change', (e) => {
      const preset = (e.target as HTMLSelectElement).value;
      if (preset === 'AsShot') {
        this.edits.temperature = this.asShotTemperature;
        this.edits.tint = this.asShotTint;
      } else if (preset === 'Auto') {
        this.applyAutoWhiteBalance();
      } else {
        const values = this.bridge.getWhiteBalancePresetValues(preset);
        if (values) {
          this.edits.temperature = values[0];
          this.edits.tint = values[1];
        }
      }
      this.inspectorController.syncSliderUI();
      this.renderCanvas();
      this.autoSaveSidecar();
    });
  }

  private async handleLoadSampleShoot(options?: {
    filename?: string;
    initialTab?: string;
  }) {
    if (this.isLoadingSamples) return;
    if (options?.initialTab) {
      this.selectInspectorTab(options.initialTab);
    }

    if (options?.filename) {
      const existingEntries = this.filmstripController.getEntries();
      const existingIdx = existingEntries.findIndex(
        (entry) => entry.name === options.filename,
      );
      if (existingIdx >= 0) {
        this.pageNavController.setMode('darkroom');
        if (existingIdx !== this.filmstripController.getActiveIndex()) {
          this.selectPhoto(existingIdx, true, false);
        }
        return;
      }
    }

    this.isLoadingSamples = true;
    this.pageNavController.setMode('darkroom');
    const spinner = this.elements['developing-spinner'];
    const spinnerText = spinner?.querySelector('.spinner-text');
    spinner?.classList.remove('hidden');

    try {
      if (options?.filename) {
        const entry = await loadSamplePhoto(
          options.filename,
          (_current, _total, name, pct) => {
            if (spinnerText) {
              const pctStr = pct !== undefined ? ` (${pct}%)` : '';
              spinnerText.textContent = `Downloading sample RAW: ${name}${pctStr}...`;
            }
          },
        );

        if (spinnerText) {
          spinnerText.textContent = 'Developing RAW frame...';
        }

        this.loadEntries([entry], entry.name);
      } else {
        const entries = await loadSampleShoot((current, total, name, pct) => {
          if (spinnerText) {
            const pctStr = pct !== undefined ? ` (${pct}%)` : '';
            spinnerText.textContent = `Downloading sample shoot [${current}/${total}]: ${name}${pctStr}...`;
          }
        });

        if (spinnerText) {
          spinnerText.textContent = 'Developing RAW frames...';
        }

        this.loadEntries(entries);
      }
    } catch (err) {
      console.error('[App] Failed to load sample shoot:', err);
      spinner?.classList.add('hidden');
      alert(`Failed to load sample shoot: ${(err as Error).message}`);
    } finally {
      this.isLoadingSamples = false;
    }
  }

  private async selectPhoto(
    idx: number,
    centerFilmstrip: boolean = false,
    keepMultiSelection: boolean = false,
  ) {
    const entries = this.filmstripController.getEntries();
    if (idx < 0 || idx >= entries.length) return;

    const requestId = ++this.selectRequestId;
    this.inspectorController.commitActiveScrub();

    // Save previous active photo edits and auto-save sidecar
    const prevIdx = this.filmstripController.getActiveIndex();
    if (prevIdx >= 0 && prevIdx < entries.length && prevIdx !== idx) {
      const prevEntry = entries[prevIdx];
      await this.saveActivePhotoState(prevEntry);
      if (requestId !== this.selectRequestId) return;
    }

    this.filmstripController.selectIndex(
      idx,
      centerFilmstrip,
      keepMultiSelection,
    );

    const entry = entries[idx];
    this.libraryGridController.syncActivePhoto(
      entry.relativePath ?? entry.name,
    );
    if (this.elements['meta-filename']) {
      this.elements['meta-filename'].innerText = entry.name;
    }
    try {
      localStorage.setItem('fp_recent_photo_name', entry.name);
    } catch (_) {}

    // Reset crop / zoom tool state immediately
    if (this.isCropActive) {
      this.cropController.hide();
      this.isCropActive = false;
      this.elements['btn-crop-tool']?.classList.remove('active');
    }
    this.viewportController.resetZoom();

    // Stage 0: Up-Front Edit & Metadata Staging
    const isRawFile = FolderIntake.isRawExtension(entry.name);
    const spinnerText =
      this.elements['developing-spinner']?.querySelector('.spinner-text');
    if (spinnerText) {
      spinnerText.textContent = isRawFile
        ? 'Developing 14-bit RAW AgX frame...'
        : 'Loading photo...';
    }

    const knownRot = this.loaderService.getCachedExif(entry.name);
    const defaultRot = knownRot?.rotation ?? 0;
    const defaultFlipH = knownRot?.flipH ?? false;
    const defaultFlipV = knownRot?.flipV ?? false;

    const record = await this.loaderService.loadPhotoRecord(
      entry,
      isRawFile,
      defaultRot,
      defaultFlipH,
      defaultFlipV,
    );

    if (requestId !== this.selectRequestId) return;

    this.edits = { ...record.edits };
    this.currentRating = record.rating;
    this.currentStatus = record.status;
    this.setMetadataFormFields(record);
    this.libraryGridController.updatePhotoMetadata(
      entry.relativePath ?? entry.name,
      {
        rating: record.rating,
        status: record.status,
        keywords: record.keywords,
        collections: record.collections,
        hasEdits: record.hasSidecarOnDisk,
      },
      false,
    );

    this.inspectorController.syncSliderUI();
    this.syncRatingFlagUI();
    if (this.edits.rotation !== undefined) {
      this.filmstripController.updateThumbnailCardOrientation(
        idx,
        this.edits.rotation,
        this.edits.flip_horizontal,
        this.edits.flip_vertical,
      );
    }
    this.updateSidecarStatusBadge(record.hasSidecarOnDisk);

    // Check High-Resolution Intermediate Texture Cache
    const cachedIntermediate = this.loaderService.getIntermediate(
      entry.name,
      this.edits,
    );
    if (cachedIntermediate) {
      this.elements['developing-spinner']?.classList.add('hidden');
      this.activeLinearData = null;
      this.activeLinearW = 0;
      this.activeLinearH = 0;
      this.activeSourceImage = null;
      this.activeSourceW = cachedIntermediate.width;
      this.activeSourceH = cachedIntermediate.height;

      this.renderer.uploadIntermediate(cachedIntermediate.bitmap);
      this.viewportController.updateCanvasDimensions();
      this.renderCanvas();
    } else {
      this.renderer.clearCanvas();
      this.elements['developing-spinner']?.classList.remove('hidden');
    }

    if (this.selectDebounceTimer) {
      clearTimeout(this.selectDebounceTimer);
      this.selectDebounceTimer = null;
    }

    const isPrewarmedHit = this.loaderService.hasPrewarmed(idx);
    const delay = isPrewarmedHit || cachedIntermediate ? 0 : 35;

    this.selectDebounceTimer = setTimeout(async () => {
      if (requestId !== this.selectRequestId) return;
      if (!cachedIntermediate) {
        this.elements['developing-spinner']?.classList.remove('hidden');
      }

      try {
        const frame = await this.loaderService.loadPhotoFrame(
          entry,
          isRawFile,
          idx,
        );
        if (requestId !== this.selectRequestId) return;

        this.currentMetadata = frame.preview.metadata;
        const discoveredCamera = formatCameraDisplayName(
          frame.preview.metadata?.camera_make,
          frame.preview.metadata?.camera_model,
        );
        if (discoveredCamera) {
          this.filmstripController.setEntryCameraName(idx, discoveredCamera);
        }
        this.libraryGridController.updatePhotoMetadata(
          entry.relativePath ?? entry.name,
          {
            cameraMake: frame.preview.metadata?.camera_make ?? undefined,
            cameraModel: frame.preview.metadata?.camera_model ?? undefined,
            lensModel: frame.preview.metadata?.lens_model ?? undefined,
            focalLength: frame.preview.metadata?.focal_length ?? undefined,
            takenTime: frame.preview.metadata?.taken_time ?? undefined,
          },
          false,
        );
        const baselineSharpness =
          frame.preview.metadata?.baseline_sharpness ?? 1.0;
        this.renderer.setBaselineSharpness(baselineSharpness);
        updateMetadataHeaderElements(this.elements, frame.preview, entry.name);
        this.recomputeCurrentLensCoefficients();

        const orientation = frame.preview.metadata?.orientation ?? 1;
        const exifOri = decodeExifOrientation(orientation);
        this.loaderService.setCachedExif(entry.name, {
          rotation: exifOri.rotation,
          flipH: exifOri.flipH,
          flipV: exifOri.flipV,
        });

        if (!record.hasSidecarOnDisk) {
          this.edits.rotation = exifOri.rotation;
          this.edits.flip_horizontal = exifOri.flipH;
          this.edits.flip_vertical = exifOri.flipV;
          record.edits.rotation = exifOri.rotation;
          record.edits.flip_horizontal = exifOri.flipH;
          record.edits.flip_vertical = exifOri.flipV;
          this.loaderService.setPhotoRecord(entry.name, record);
          this.filmstripController.updateThumbnailCardOrientation(
            idx,
            exifOri.rotation,
            exifOri.flipH,
            exifOri.flipV,
          );
        }

        this.asShotTemperature = this.edits.temperature || 5500.0;
        this.asShotTint = this.edits.tint || 0.0;
        this.renderer.setAsShotWhiteBalance(
          this.asShotTemperature,
          this.asShotTint,
        );

        if (frame.linearData && frame.linearW > 0 && frame.linearH > 0) {
          this.activeLinearData = frame.linearData;
          this.activeLinearW = frame.linearW;
          this.activeLinearH = frame.linearH;
          this.activeSourceImage = null;
          this.activeSourceW = 0;
          this.activeSourceH = 0;
          this.renderer.uploadLinearRec2020Texture(
            frame.linearW,
            frame.linearH,
            frame.linearData,
          );
        } else {
          this.activeLinearData = null;
          this.activeLinearW = 0;
          this.activeLinearH = 0;
          this.activeSourceImage = frame.imgBitmap;
          this.activeSourceW = frame.imgBitmap ? frame.imgBitmap.width : 1920;
          this.activeSourceH = frame.imgBitmap ? frame.imgBitmap.height : 1080;
          if (frame.imgBitmap) {
            this.renderer.uploadImage(frame.imgBitmap);
          }
        }

        this.viewportController.updateCanvasDimensions();
        this.onCurveChange(false);

        this.loaderService.scheduleIntermediateSnapshot(
          entry.name,
          this.edits,
          this.renderer,
          this.viewportController.getZoom() === 1.0 &&
            !this.isCropActive &&
            !this.isOriginalPeek,
        );

        // Prewarm adjacent frames
        if (idx > 0) this.loaderService.prewarmPhoto(idx - 1, entries[idx - 1]);
        if (idx < entries.length - 1)
          this.loaderService.prewarmPhoto(idx + 1, entries[idx + 1]);
      } catch (err) {
        if (requestId === this.selectRequestId) {
          console.error(`[App] Error developing photo ${entry.name}:`, err);
        }
      } finally {
        if (requestId === this.selectRequestId) {
          this.elements['developing-spinner']?.classList.add('hidden');
        }
      }
    }, delay);
  }

  private clearActivePhotoDisplay() {
    this.selectRequestId++;
    if (this.selectDebounceTimer) {
      clearTimeout(this.selectDebounceTimer);
      this.selectDebounceTimer = null;
    }
    this.elements['developing-spinner']?.classList.add('hidden');
    if (this.isCropActive) {
      this.cropController.hide();
      this.isCropActive = false;
      this.elements['btn-crop-tool']?.classList.remove('active');
    }
    this.viewportController.resetZoom();

    this.activeLinearData = null;
    this.activeLinearW = 0;
    this.activeLinearH = 0;
    this.activeSourceImage = null;
    this.activeSourceW = 0;
    this.activeSourceH = 0;
    this.currentMetadata = {};
    this.currentLensCoefficients = null;
    this.renderer.setLensCoefficients(null);
    this.renderer.clearCanvas();

    const hasEntries = this.filmstripController.getEntries().length > 0;
    if (this.elements['meta-filename']) {
      this.elements['meta-filename'].innerText = hasEntries
        ? 'No Matching Photos'
        : 'No Photo Selected';
    }
    for (const id of [
      'meta-dimensions',
      'meta-camera',
      'meta-iso',
      'meta-aperture',
      'meta-shutter',
    ]) {
      if (this.elements[id]) {
        this.elements[id].innerText = '—';
      }
    }
  }

  private syncFilmstripFilterUI(
    totalCount: number,
    cameraCounts: Array<{ cameraName: string; count: number }>,
  ) {
    const controls = this.elements['filmstrip-filter-controls'];
    if (controls) {
      controls.classList.toggle('hidden', totalCount === 0);
    }

    const rawOnly = this.filmstripController.getRawOnlyFilter();
    const allBtn = this.elements['btn-filter-all-formats'];
    const rawBtn = this.elements['btn-filter-raw-only'];
    if (allBtn) {
      allBtn.classList.toggle('active', !rawOnly);
      allBtn.setAttribute('aria-pressed', (!rawOnly).toString());
    }
    if (rawBtn) {
      rawBtn.classList.toggle('active', rawOnly);
      rawBtn.setAttribute('aria-pressed', rawOnly.toString());
    }

    const selectEl = this.elements['select-filter-camera'] as
      | HTMLSelectElement
      | undefined;
    if (selectEl) {
      const activeCamera = this.filmstripController.getCameraFilter();
      const displayCounts = [...cameraCounts];
      if (
        activeCamera &&
        !displayCounts.some((c) => c.cameraName === activeCamera)
      ) {
        displayCounts.push({ cameraName: activeCamera, count: 0 });
      }

      if (document.activeElement === selectEl) {
        this.pendingCameraSelectRefresh = { totalCount, cameraCounts };
        return;
      }

      const signature = `${activeCamera ?? ''}||${displayCounts
        .map((c) => `${c.cameraName}:${c.count}`)
        .join('|')}`;
      if (signature === this.lastCameraSelectSignature) {
        return;
      }
      this.lastCameraSelectSignature = signature;

      selectEl.classList.toggle('hidden', displayCounts.length === 0);
      selectEl.innerHTML = '';

      const allOption = document.createElement('option');
      allOption.value = '';
      allOption.textContent = 'All Cameras';
      selectEl.appendChild(allOption);

      for (const item of displayCounts) {
        const opt = document.createElement('option');
        opt.value = item.cameraName;
        opt.textContent = `${item.cameraName} (${item.count})`;
        selectEl.appendChild(opt);
      }
      selectEl.value = activeCamera ?? '';
    }
  }

  public recomputeCurrentLensCoefficients(): void {
    const meta = this.currentMetadata;
    const make = meta?.camera_make ?? '';
    const model = meta?.camera_model ?? '';
    const lens = meta?.lens_model ?? '';
    const focal = meta?.focal_length ?? 0;
    const aperture = meta?.aperture;

    if (!make && !model && !lens) {
      this.currentLensCoefficients = null;
      this.renderer.setLensCoefficients(null);
      this.inspectorController.updateLensCorrectionUI(null);
      return;
    }

    const coeffs = this.bridge.resolveLensCoefficients(
      make,
      model,
      lens,
      focal,
      aperture,
    );
    this.currentLensCoefficients = coeffs;
    this.renderer.setLensCoefficients(coeffs);
    this.inspectorController.updateLensCorrectionUI(coeffs, lens);
    this.renderCanvas();
    this.scheduleHistogramUpdate();
  }

  private setMetadataFormFields(xmp: Partial<XmpPayload>) {
    if (this.elements['meta-input-title']) {
      (this.elements['meta-input-title'] as HTMLInputElement).value =
        xmp.title || '';
    }
    if (this.elements['meta-input-caption']) {
      (this.elements['meta-input-caption'] as HTMLTextAreaElement).value =
        xmp.description || '';
    }
    if (this.elements['meta-input-creator']) {
      (this.elements['meta-input-creator'] as HTMLInputElement).value =
        xmp.creator || '';
    }
    if (this.elements['meta-input-keywords']) {
      (this.elements['meta-input-keywords'] as HTMLInputElement).value = (
        xmp.keywords || []
      ).join(', ');
    }
  }

  private updateSidecarStatusBadge(synced: boolean) {
    const el = this.elements['meta-sidecar-status'];
    if (el) {
      el.innerText = synced ? '.xmp Synced' : 'Session RAM';
      el.style.color = synced ? '#4ade80' : 'var(--text-muted)';
    }
  }

  private onCurveChange(autoSave: boolean = true) {
    this.edits.curves = this.curveWidget.getPoints();
    const lut = this.bridge.evaluateCurves(this.edits.curves);
    this.renderer.updateToneCurvesLut(lut);
    this.renderCanvas();
    if (autoSave) {
      this.autoSaveSidecar();
      const activeIdx = this.filmstripController.getActiveIndex();
      if (activeIdx >= 0) {
        const orientation = this.currentMetadata?.orientation ?? 1;
        const isMod = hasModifications(
          this.edits,
          orientation,
          this.currentRating,
          this.currentStatus,
        );
        this.filmstripController.updateThumbnailCardModifiedBadge(
          activeIdx,
          isMod,
        );
      }
    }
  }

  public selectInspectorTab(tab: string) {
    this.inspectorController.selectInspectorTab(tab);
  }

  public toggleMetadataPanel(show?: boolean) {
    const sidebar = document.getElementById('metadata-sidebar');
    if (!sidebar) return;
    const shouldShow = show ?? sidebar.classList.contains('hidden');
    sidebar.classList.toggle('hidden', !shouldShow);
    document
      .getElementById('metadata-backdrop')
      ?.classList.toggle('hidden', !shouldShow);
    const btn = this.elements['btn-toggle-metadata'];
    if (btn) {
      btn.classList.toggle('active', shouldShow);
      btn.setAttribute('aria-expanded', String(shouldShow));
    }
    this.renderCanvas();
  }

  public resetAllEdits() {
    const orientation = this.currentMetadata?.orientation ?? 1;
    const exifOri = decodeExifOrientation(orientation);
    const isRaw = this.isCurrentPhotoRaw();
    this.edits = getDefaultEdits(isRaw);
    this.edits.rotation = exifOri.rotation;
    this.edits.flip_horizontal = exifOri.flipH;
    this.edits.flip_vertical = exifOri.flipV;

    const idx = this.filmstripController.getActiveIndex();
    if (idx >= 0) {
      this.filmstripController.updateThumbnailCardOrientation(
        idx,
        exifOri.rotation,
        exifOri.flipH,
        exifOri.flipV,
      );
    }
    if (this.isCropActive) {
      this.cropController.resetCrop();
    }
    this.viewportController.resetZoom();
    this.curveWidget.resetAllChannels();
    this.inspectorController.syncSliderUI();
    this.viewportController.updateCanvasDimensions();
    this.renderCanvas();
    this.autoSaveSidecar();
    console.log(
      `⚡ [App] Reset all edits to as-shot defaults (isRaw: ${isRaw})`,
    );
  }

  public rotateImage(deltaDeg: number) {
    const idx = this.filmstripController.getActiveIndex();
    if (idx < 0) return;
    const curRot = this.edits.rotation ?? 0;
    let newRot = (curRot + deltaDeg) % 360;
    if (newRot < 0) newRot += 360;
    this.edits.rotation = newRot;
    this.filmstripController.updateThumbnailCardOrientation(
      idx,
      newRot,
      this.edits.flip_horizontal,
      this.edits.flip_vertical,
    );
    this.viewportController.updateCanvasDimensions();
    this.renderCanvas();
    this.autoSaveSidecar();
    if (this.isCropActive) {
      this.updateCropOverlayPosition();
    }
  }

  public toggleCropMode(force?: boolean) {
    const idx = this.filmstripController.getActiveIndex();
    if (idx < 0) return;
    const nextState = force !== undefined ? force : !this.isCropActive;
    if (this.isCropActive === nextState) return;
    this.isCropActive = nextState;

    const btnCrop = this.elements['btn-crop-tool'];
    btnCrop?.classList.toggle('active', this.isCropActive);

    if (this.isCropActive) {
      this.mobileChromeController?.cancelPeek();
      this.updatePeekBadge();
      this.viewportController.resetZoom();
      this.viewportController.updateCanvasDimensions();
      this.renderCanvas();

      requestAnimationFrame(() => {
        this.updateCropOverlayPosition();
        const isOrthogonal =
          this.edits.rotation === 90 || this.edits.rotation === 270;
        const w = isOrthogonal
          ? this.activeLinearH || this.activeSourceH || 1
          : this.activeLinearW || this.activeSourceW || 1;
        const h = isOrthogonal
          ? this.activeLinearW || this.activeSourceW || 1
          : this.activeLinearH || this.activeSourceH || 1;
        const aspect = w / h;
        this.cropController.show(
          {
            left: this.edits.crop_left ?? 0.0,
            top: this.edits.crop_top ?? 0.0,
            right: this.edits.crop_right ?? 1.0,
            bottom: this.edits.crop_bottom ?? 1.0,
          },
          aspect,
          this.edits.crop_angle ?? 0.0,
        );
      });
    } else {
      this.cropController.hide();
      this.viewportController.updateCanvasDimensions();
      this.renderCanvas();
      this.updatePeekBadge();
      this.autoSaveSidecar();
    }
  }

  private updateCropOverlayPosition() {
    const wrapper = document.getElementById('canvas-wrapper') as HTMLElement;
    if (!wrapper) return;

    const bounds = this.renderer.getPhotoViewportBounds(this.edits, true);
    const canvas = this.renderer.glContext.canvas as HTMLCanvasElement;
    const scaleX = wrapper.clientWidth / Math.max(canvas.width, 1);
    const scaleY = wrapper.clientHeight / Math.max(canvas.height, 1);

    const imgW = this.activeLinearW || this.activeSourceW || 1920;
    const imgH = this.activeLinearH || this.activeSourceH || 1080;
    const isOrthogonal =
      this.edits.rotation === 90 || this.edits.rotation === 270;
    const dispW = isOrthogonal ? imgH : imgW;
    const dispH = isOrthogonal ? imgW : imgH;
    const imgAspect = dispW / Math.max(dispH, 1);

    this.cropController.setImageRect(
      {
        x: bounds.x * scaleX,
        y: bounds.y * scaleY,
        width: bounds.width * scaleX,
        height: bounds.height * scaleY,
      },
      imgAspect,
    );
  }

  private renderCanvas() {
    if (this.filmstripController.getActiveIndex() >= 0) {
      this.renderer.render(
        this.edits,
        this.isOriginalPeek,
        this.viewportController.getZoom(),
        this.viewportController.getPan(),
        this.isCropActive,
      );
      this.updatePeekBadge();
      this.scheduleHistogramUpdate();
    }
  }

  private scheduleHistogramUpdate() {
    if (!this.histogramWidget || this.histogramWidget.getIsCollapsed()) {
      return;
    }
    if (this.histogramDebounceTimer) {
      clearTimeout(this.histogramDebounceTimer);
    }
    this.histogramDebounceTimer = setTimeout(() => {
      this.histogramDebounceTimer = null;
      if (
        this.activeLinearData &&
        this.activeLinearW > 0 &&
        this.activeLinearH > 0
      ) {
        const lc = this.currentLensCoefficients;
        const vigK1 = lc?.has_vignetting ? (lc.vignetting[0] ?? 0.0) : 0.0;
        const vigK2 = lc?.has_vignetting ? (lc.vignetting[1] ?? 0.0) : 0.0;
        const vigK3 = lc?.has_vignetting ? (lc.vignetting[2] ?? 0.0) : 0.0;
        const hist = this.bridge.computeEvHistogram(
          this.activeLinearData,
          this.activeLinearW,
          this.activeLinearH,
          this.edits,
          (this.edits.lens_correction_enabled ?? false) &&
            (lc?.has_distortion ?? false),
          (this.edits.tca_correction_enabled ?? true) && (lc?.has_tca ?? false),
          (this.edits.vignetting_correction_enabled ?? false) &&
            (lc?.has_vignetting ?? false),
          vigK1,
          vigK2,
          vigK3,
        );
        this.histogramWidget.setRecord(hist);
      } else {
        this.histogramWidget.setRecord(null);
      }
    }, 24);
  }

  private updatePeekBadge() {
    const hasPhoto = this.filmstripController.getActiveIndex() >= 0;
    const isPeeking = hasPhoto && this.isOriginalPeek;
    const badge = this.elements['peek-badge'];
    if (badge) {
      badge.textContent = 'Original';
      badge.classList.toggle('hidden', !isPeeking);
      badge.classList.toggle('visible', isPeeking);
    }

    const desktopPeekBtn = this.elements['btn-original-peek'];
    if (desktopPeekBtn) {
      desktopPeekBtn.classList.toggle('active', isPeeking);
      desktopPeekBtn.setAttribute('aria-pressed', String(isPeeking));
    }

    const canvasOrigPill = document.getElementById('btn-canvas-orig-peek');
    if (canvasOrigPill) {
      canvasOrigPill.classList.toggle('hidden', !hasPhoto || this.isCropActive);
      canvasOrigPill.classList.toggle('active', isPeeking);
      canvasOrigPill.setAttribute('aria-pressed', String(isPeeking));
    }
  }

  private syncRatingFlagUI() {
    const idx = this.filmstripController.getActiveIndex();
    this.inspectorController.syncRatingFlagUI(
      this.currentRating,
      this.currentStatus,
      idx,
    );
    this.filmstripController.updateRatingFlagBadge(
      idx,
      this.currentRating,
      this.currentStatus,
    );
  }

  private getActivePhotoRecord(): PhotoRecord {
    const activeEntry = this.filmstripController.getActiveEntry();
    const existing = activeEntry
      ? this.loaderService.getPhotoRecord(activeEntry.name)
      : undefined;

    const titleEl = this.elements['meta-input-title'] as
      | HTMLInputElement
      | undefined;
    const title =
      titleEl !== undefined ? titleEl.value.trim() : existing?.title || '';

    const descEl = this.elements['meta-input-caption'] as
      | HTMLTextAreaElement
      | undefined;
    const description =
      descEl !== undefined ? descEl.value.trim() : existing?.description || '';

    const creatorEl = this.elements['meta-input-creator'] as
      | HTMLInputElement
      | undefined;
    const creator =
      creatorEl !== undefined
        ? creatorEl.value.trim()
        : existing?.creator || '';

    const kwEl = this.elements['meta-input-keywords'] as
      | HTMLInputElement
      | undefined;
    const keywords =
      kwEl !== undefined
        ? kwEl.value
            .split(',')
            .map((s) => s.trim())
            .filter(Boolean)
        : existing?.keywords || [];

    return {
      edits: { ...this.edits },
      rating: this.currentRating,
      status: this.currentStatus,
      title,
      description,
      creator,
      keywords,
      collections: existing?.collections,
      hasSidecarOnDisk: existing?.hasSidecarOnDisk ?? false,
    };
  }

  private loadEntries(entries: PhotoFileEntry[], initialName?: string | null) {
    this.pageNavController.setMode('darkroom');
    this.filmstripController.loadPhotos(entries, initialName);
    this.libraryGridController.setEntries(entries, (name) =>
      this.loaderService.getPhotoRecord(name),
    );
  }

  private applyRatingFromInput(rating: number) {
    if (this.libraryGridController.getViewMode() === 'grid') {
      this.libraryGridController.applyBatchRating(rating);
      return;
    }
    this.currentRating = rating;
    this.syncRatingFlagUI();
    this.autoSaveSidecar();
    const active = this.filmstripController.getActiveEntry();
    if (active) {
      this.libraryGridController.updatePhotoMetadata(
        active.relativePath ?? active.name,
        { rating },
      );
    }
  }

  private toggleFlagFromInput(targetFlag: 'Pick' | 'Reject') {
    if (this.libraryGridController.getViewMode() === 'grid') {
      this.libraryGridController.toggleBatchStatus(targetFlag);
      return;
    }
    const nextStatus =
      this.currentStatus === targetFlag ? 'Unflagged' : targetFlag;
    this.applyStatusFromInput(nextStatus);
  }

  private applyStatusFromInput(status: string) {
    if (this.libraryGridController.getViewMode() === 'grid') {
      this.libraryGridController.applyBatchStatus(status);
      return;
    }
    this.currentStatus = status;
    this.syncRatingFlagUI();
    this.autoSaveSidecar();
    const active = this.filmstripController.getActiveEntry();
    if (active) {
      this.libraryGridController.updatePhotoMetadata(
        active.relativePath ?? active.name,
        { status },
      );
    }
  }

  private async saveActivePhotoState(entry: PhotoFileEntry) {
    const record = this.getActivePhotoRecord();
    const orientation = this.currentMetadata?.orientation ?? 1;
    const saved = await this.loaderService.autoSaveSidecar(
      entry,
      record,
      orientation,
    );
    if (saved) {
      this.updateSidecarStatusBadge(true);
      this.libraryGridController.updatePhotoMetadata(
        entry.relativePath ?? entry.name,
        {
          hasEdits: true,
          keywords: record.keywords,
        },
        false,
      );
    }
  }

  private async autoSaveSidecar() {
    const entry = this.filmstripController.getActiveEntry();
    if (!entry) return;

    this.loaderService.scheduleIntermediateSnapshot(
      entry.name,
      this.edits,
      this.renderer,
      this.viewportController.getZoom() === 1.0 &&
        !this.isCropActive &&
        !this.isOriginalPeek,
    );

    await this.saveActivePhotoState(entry);
  }

  private openExportModal() {
    const photos = this.filmstripController.getSelectedPhotos();
    if (photos.length === 0) return;
    this.exportModal.open(photos);
  }

  private getParityModal(): ParityModal {
    if (!this.parityModal) {
      this.parityModal = new ParityModal();
      this.parityModal.init(
        this.renderer,
        () => this.edits,
        () => {
          if (this.filmstripController.getActiveIndex() < 0) return null;
          if (
            this.activeLinearData &&
            this.activeLinearW > 0 &&
            this.activeLinearH > 0
          ) {
            return {
              isLinearRec2020: true,
              width: this.activeLinearW,
              height: this.activeLinearH,
              linearData: this.activeLinearData,
            };
          } else if (
            this.activeSourceImage &&
            this.activeSourceW > 0 &&
            this.activeSourceH > 0
          ) {
            return {
              isLinearRec2020: false,
              width: this.activeSourceW,
              height: this.activeSourceH,
              imageSource: this.activeSourceImage,
            };
          }
          return null;
        },
      );
    }
    return this.parityModal;
  }

  private async handleExport(
    photos: PhotoFileEntry[],
    options: ExportExecutionOptions,
    onProgress: (status: string, current: number, total: number) => void,
  ): Promise<{ success: boolean; message: string }> {
    const activeEntry = this.filmstripController.getActiveEntry();
    return this.loaderService.handleExport(
      photos,
      activeEntry?.name ?? null,
      this.edits,
      (isRaw) => getDefaultEdits(isRaw),
      options,
      onProgress,
    );
  }

  private getSceneLuminances(): Float32Array {
    const canvas = document.getElementById(
      'darkroom-canvas',
    ) as HTMLCanvasElement;
    const gl = canvas?.getContext('webgl2') as WebGL2RenderingContext;
    if (!gl) return new Float32Array(0);

    const sampleW = Math.min(100, canvas.width);
    const sampleH = Math.min(100, canvas.height);
    const startX = Math.max(0, Math.floor((canvas.width - sampleW) / 2));
    const startY = Math.max(0, Math.floor((canvas.height - sampleH) / 2));
    const pixels = new Uint8Array(sampleW * sampleH * 4);
    gl.readPixels(
      startX,
      startY,
      sampleW,
      sampleH,
      gl.RGBA,
      gl.UNSIGNED_BYTE,
      pixels,
    );

    const lums = new Float32Array(sampleW * sampleH);
    for (let i = 0; i < lums.length; i++) {
      const r = pixels[i * 4] / 255.0;
      const g = pixels[i * 4 + 1] / 255.0;
      const b = pixels[i * 4 + 2] / 255.0;
      lums[i] = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    }
    return lums;
  }

  public applyAutoTone() {
    if (this.filmstripController.getActiveIndex() < 0) return;

    let adj: AutoAdjustmentsResult | null = null;
    if (
      this.activeLinearData &&
      this.activeLinearW > 0 &&
      this.activeLinearH > 0
    ) {
      adj = this.bridge.computeAutoAdjustments(
        this.activeLinearData,
        this.activeLinearW,
        this.activeLinearH,
      );
    }

    if (!adj) {
      const lums = this.getSceneLuminances();
      if (lums.length > 0) {
        adj = this.bridge.computeAutoAdjustmentsFromLuminances(lums);
      }
    }

    if (adj) {
      this.edits.exposure = adj.exposure;
      this.edits.contrast = adj.contrast;
      this.edits.highlights = adj.highlights;
      this.edits.shadows = adj.shadows;
      this.inspectorController.syncSliderUI();
      this.renderCanvas();
      this.autoSaveSidecar();
    }
  }

  public applyAutoWhiteBalance() {
    if (this.filmstripController.getActiveIndex() < 0) return;

    let wb: { temperature: number; tint: number } | null = null;
    if (
      this.activeLinearData &&
      this.activeLinearW > 0 &&
      this.activeLinearH > 0
    ) {
      wb = this.bridge.computeAutoWhiteBalance(
        this.activeLinearData,
        this.activeLinearW,
        this.activeLinearH,
      );
    }

    if (!wb) {
      const canvas = document.getElementById(
        'darkroom-canvas',
      ) as HTMLCanvasElement;
      const gl = canvas?.getContext('webgl2') as WebGL2RenderingContext;
      if (gl) {
        const readW = Math.min(100, canvas.width);
        const readH = Math.min(100, canvas.height);
        const pixels = new Uint8Array(readW * readH * 4);
        gl.readPixels(0, 0, readW, readH, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
        let rSum = 0,
          gSum = 0,
          bSum = 0,
          count = 0;
        for (let i = 0; i < readW * readH; i++) {
          const r = pixels[i * 4] / 255.0;
          const g = pixels[i * 4 + 1] / 255.0;
          const b = pixels[i * 4 + 2] / 255.0;
          const y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
          if (y >= 0.05 && y <= 0.85) {
            rSum += r;
            gSum += g;
            bSum += b;
            count++;
          }
        }
        if (count > 20) {
          wb = this.bridge.calculateWhiteBalanceFromSample(
            rSum / count,
            gSum / count,
            bSum / count,
          );
        }
      }
    }

    if (wb) {
      this.edits.temperature = wb.temperature;
      this.edits.tint = wb.tint;
      this.inspectorController.syncSliderUI();
      this.renderCanvas();
      this.autoSaveSidecar();
    }
  }
}

// Instantiate and start app when DOM is ready
window.addEventListener('DOMContentLoaded', () => {
  const app = new DarkroomApp();
  app.init();
});
