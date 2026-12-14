import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  type KeyboardActions,
  KeyboardShortcutController,
} from '../controllers/KeyboardShortcutController';
import {
  LibraryGridController,
  type LibraryGridDelegate,
} from '../controllers/LibraryGridController';
import type { PhotoFileEntry } from '../FolderIntake';

function renderStory57Dom(): void {
  document.body.innerHTML = `
    <header>
      <button id="btn-toggle-library" type="button" aria-expanded="false">Library</button>
      <button id="btn-view-loupe" class="view-mode-btn active" type="button" aria-pressed="true">Loupe</button>
      <button id="btn-view-grid" class="view-mode-btn" type="button" aria-pressed="false">Grid</button>
    </header>
    <div id="view-darkroom" class="workspace-container">
      <div id="library-backdrop" class="library-backdrop hidden"></div>
      <aside class="library-drawer hidden" id="library-drawer">
        <button id="btn-close-library" type="button">×</button>
        <div id="library-scope-list">
          <button class="library-nav-item active" data-lib-scope="all" type="button">
            <span>All Photos</span><span id="lib-count-all">0</span>
          </button>
          <button class="library-nav-item" data-lib-scope="raw" type="button">
            <span>RAW Negatives</span><span id="lib-count-raw">0</span>
          </button>
          <button class="library-nav-item" data-lib-scope="picks" type="button">
            <span>Picks</span><span id="lib-count-picks">0</span>
          </button>
          <button class="library-nav-item" data-lib-scope="rejects" type="button">
            <span>Rejects</span><span id="lib-count-rejects">0</span>
          </button>
        </div>
        <div id="library-camera-list"></div>
        <input type="text" id="input-new-manual-album" />
        <button id="btn-create-manual-album" type="button">+</button>
        <div id="library-album-list"></div>
        <button id="btn-toggle-smart-builder" type="button">+ New</button>
        <div id="smart-album-builder" class="hidden">
          <input type="text" id="smart-album-name" />
          <select id="smart-album-match-mode"><option value="all" selected>All</option><option value="any">Any</option></select>
          <select id="smart-rule-min-rating"><option value="0">Any</option><option value="4">4★+</option></select>
          <select id="smart-rule-status"><option value="any">Any</option><option value="Pick">Pick</option></select>
          <input type="checkbox" id="smart-rule-raw-only" />
          <input type="checkbox" id="smart-rule-has-edits" />
          <input type="text" id="smart-rule-keyword" />
          <button id="btn-cancel-smart-album" type="button">Cancel</button>
          <button id="btn-save-smart-album" type="button">Save</button>
        </div>
        <div id="library-smart-album-list"></div>
      </aside>
      <main class="viewport-main">
        <div id="canvas-wrapper"></div>
        <section id="contact-sheet-view" class="contact-sheet-view hidden">
          <span id="grid-scope-title">All Photos</span>
          <span id="grid-count-label">0 Photos</span>
          <input type="search" id="grid-search-input" />
          <select id="grid-rating-filter"><option value="0">All</option><option value="4">4★+</option></select>
          <button class="grid-flag-btn active" data-grid-flag="all" type="button">All</button>
          <button class="grid-flag-btn" data-grid-flag="pick" type="button">Picks</button>
          <button class="grid-flag-btn" data-grid-flag="reject" type="button">Rejects</button>
          <select id="grid-sort-select">
            <option value="FileName" selected>Filename</option>
            <option value="DateNewest">Newest</option>
            <option value="RatingDescending">Rating</option>
            <option value="CustomSequence">Custom Sequence</option>
          </select>
          <button class="grid-density-btn" data-grid-density="sm" type="button">S</button>
          <button class="grid-density-btn active" data-grid-density="md" type="button">M</button>
          <button class="grid-density-btn" data-grid-density="lg" type="button">L</button>
          <div id="grid-batch-bar" class="hidden">
            <span id="grid-selection-count">0 selected</span>
            <select id="grid-batch-album-select"></select>
            <button id="btn-grid-add-album" type="button">Add to Album</button>
            <button id="btn-grid-select-all" type="button">Select All</button>
            <button id="btn-grid-clear-selection" type="button">Clear</button>
          </div>
          <div class="contact-sheet-scroll">
            <div id="contact-sheet-grid" class="contact-sheet-grid density-md"></div>
            <div id="grid-empty-state" class="hidden">
              <button id="btn-grid-reset-filters" type="button">Show All Photos</button>
            </div>
          </div>
        </section>
        <footer class="filmstrip-container"></footer>
      </main>
    </div>
  `;
}

describe('Story 5.7 Contact Sheet Grid & Library Drawer (WASM LibrarySession)', () => {
  let controller: LibraryGridController;
  let delegate: LibraryGridDelegate;
  const sampleEntries: PhotoFileEntry[] = [
    { name: '001_ALPINE.RAF' },
    { name: '002_HARBOR.RAF' },
    { name: '003_STREET.JPG' },
  ];

  beforeEach(() => {
    localStorage.clear();
    renderStory57Dom();
    delegate = {
      getThumbnailUrl: vi.fn().mockReturnValue(undefined),
      getCardOrientation: vi.fn().mockReturnValue(undefined),
      onRequestThumbnail: vi.fn(),
      onSelectPhoto: vi.fn(),
      onOpenLoupe: vi.fn(),
      onViewModeChanged: vi.fn(),
      onDrawerStateChanged: vi.fn(),
      onPersistPhotoMetadata: vi.fn(),
      onPersistAlbumSequence: vi.fn(),
    };
    controller = new LibraryGridController(delegate);
    controller.bind();
    controller.setEntries(sampleEntries);
    controller.updatePhotoMetadata('001_ALPINE.RAF', {
      cameraMake: 'FUJIFILM',
      cameraModel: 'X-Pro3',
      takenTime: 1000,
      rating: 5,
      status: 'Pick',
      keywords: ['alpine', 'dawn'],
      hasEdits: true,
    });
    controller.updatePhotoMetadata('002_HARBOR.RAF', {
      cameraMake: 'FUJIFILM',
      cameraModel: 'X-Pro3',
      takenTime: 2000,
      rating: 3,
      status: 'Unflagged',
    });
    controller.updatePhotoMetadata('003_STREET.JPG', {
      cameraMake: 'Leica',
      cameraModel: 'M11',
      takenTime: 3000,
      rating: 1,
      status: 'Reject',
    });
  });

  afterEach(() => {
    controller.dispose();
    document.body.innerHTML = '';
    vi.restoreAllMocks();
  });

  it('switches Loupe/Grid view modes and toggles Library Drawer visibility', () => {
    const canvasWrapper = document.getElementById('canvas-wrapper')!;
    const gridView = document.getElementById('contact-sheet-view')!;
    const drawer = document.getElementById('library-drawer')!;

    expect(controller.getViewMode()).toBe('loupe');
    expect(gridView.classList.contains('hidden')).toBe(true);

    document.getElementById('btn-view-grid')!.click();
    expect(controller.getViewMode()).toBe('grid');
    expect(canvasWrapper.classList.contains('hidden')).toBe(true);
    expect(gridView.classList.contains('hidden')).toBe(false);
    expect(delegate.onViewModeChanged).toHaveBeenCalledWith('grid');

    document.getElementById('btn-toggle-library')!.click();
    expect(controller.isDrawerOpen()).toBe(true);
    expect(drawer.classList.contains('hidden')).toBe(false);

    document.getElementById('btn-view-loupe')!.click();
    expect(controller.getViewMode()).toBe('loupe');
    expect(canvasWrapper.classList.contains('hidden')).toBe(false);
    expect(gridView.classList.contains('hidden')).toBe(true);
  });

  it('aggregates sidebar badges, camera filters, search, and Smart Albums in Rust WASM', () => {
    expect(document.getElementById('lib-count-all')!.textContent).toBe('3');
    expect(document.getElementById('lib-count-raw')!.textContent).toBe('2');
    expect(document.getElementById('lib-count-picks')!.textContent).toBe('1');
    expect(document.getElementById('lib-count-rejects')!.textContent).toBe('1');

    // Camera scope rendered from WasmLibrarySession.sidebar_counts()
    const cameraBtns = Array.from(
      document.querySelectorAll('#library-camera-list .library-nav-item'),
    );
    expect(cameraBtns.length).toBe(2);
    expect(cameraBtns[0].textContent).toContain('FUJIFILM X-Pro3');

    (cameraBtns[0] as HTMLButtonElement).click();
    expect(controller.getVisiblePaths()).toEqual([
      '001_ALPINE.RAF',
      '002_HARBOR.RAF',
    ]);

    // Search filter narrows inside active scope
    const searchInput = document.getElementById(
      'grid-search-input',
    ) as HTMLInputElement;
    searchInput.value = 'alpine';
    searchInput.dispatchEvent(new Event('input'));
    expect(controller.getVisiblePaths()).toEqual(['001_ALPINE.RAF']);
    searchInput.value = '';
    searchInput.dispatchEvent(new Event('input'));

    // Built-in Smart Album: Picked RAWs
    const smartBtns = Array.from(
      document.querySelectorAll('#library-smart-album-list .library-nav-item'),
    );
    const pickedRawBtn = smartBtns.find((b) =>
      b.textContent?.includes('Picked RAWs'),
    ) as HTMLButtonElement;
    pickedRawBtn.click();
    expect(controller.getVisiblePaths()).toEqual(['001_ALPINE.RAF']);

    // Custom Smart Album creation & evaluation via Rust predicate AST
    document.getElementById('btn-toggle-smart-builder')!.click();
    (document.getElementById('smart-album-name') as HTMLInputElement).value =
      'Top Selects';
    (
      document.getElementById('smart-rule-min-rating') as HTMLSelectElement
    ).value = '4';
    document.getElementById('btn-save-smart-album')!.click();
    expect(controller.getVisiblePaths()).toEqual(['001_ALPINE.RAF']);
  });

  it('supports grid selection, Shift-range culling, Manual Album assignment, and drag sequence reorder', () => {
    controller.setViewMode('grid');
    // Default order is deterministic FileName so tiles never jump during lazy decode
    expect(controller.getVisiblePaths()).toEqual([
      '001_ALPINE.RAF',
      '002_HARBOR.RAF',
      '003_STREET.JPG',
    ]);

    controller.setSortOrder('DateNewest');
    expect(controller.getVisiblePaths()).toEqual([
      '003_STREET.JPG',
      '002_HARBOR.RAF',
      '001_ALPINE.RAF',
    ]);

    const tile0 = document.getElementById('grid-tile-2')!; // 003_STREET.JPG (visible pos 0)
    const tile1 = document.getElementById('grid-tile-1')!; // 002_HARBOR.RAF (visible pos 1)
    tile0.dispatchEvent(new MouseEvent('click', { bubbles: true }));
    tile1.dispatchEvent(
      new MouseEvent('click', { bubbles: true, shiftKey: true }),
    );
    expect(controller.getSelectedPaths()).toEqual([
      '003_STREET.JPG',
      '002_HARBOR.RAF',
    ]);

    // Batch cull rating propagates to persistence delegate
    const ratedPaths = controller.applyBatchRating(4);
    expect(ratedPaths).toEqual(['003_STREET.JPG', '002_HARBOR.RAF']);
    expect(delegate.onPersistPhotoMetadata).toHaveBeenCalledWith(2, {
      rating: 4,
    });
    expect(delegate.onPersistPhotoMetadata).toHaveBeenCalledWith(1, {
      rating: 4,
    });

    // Create Manual Album from multi-selection + reorder custom sequence in Rust
    (
      document.getElementById('input-new-manual-album') as HTMLInputElement
    ).value = 'Portfolio';
    document.getElementById('btn-create-manual-album')!.click();
    controller.selectManualAlbum('Portfolio');
    expect(controller.getVisiblePaths()).toEqual([
      '003_STREET.JPG',
      '002_HARBOR.RAF',
    ]);

    const positions = controller.reorderActiveManualAlbum(
      ['002_HARBOR.RAF'],
      0,
    );
    expect(positions.map((p) => [p.photo_id, p.position])).toEqual([
      ['002_HARBOR.RAF', 1000],
      ['003_STREET.JPG', 2000],
    ]);
    expect(controller.getVisiblePaths()).toEqual([
      '002_HARBOR.RAF',
      '003_STREET.JPG',
    ]);
    expect(delegate.onPersistAlbumSequence).toHaveBeenCalled();

    // Double-click opens Loupe on the clicked tile
    document
      .getElementById('grid-tile-1')!
      .dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
    expect(delegate.onOpenLoupe).toHaveBeenCalledWith(1);

    // Density toggle
    document.querySelector<HTMLElement>('[data-grid-density="lg"]')!.click();
    expect(
      document
        .getElementById('contact-sheet-grid')!
        .classList.contains('density-lg'),
    ).toBe(true);
  });

  it('wires Grid/Drawer keyboard shortcuts and shields #grid-search-input', () => {
    const actions: KeyboardActions = {
      onEscape: vi.fn(),
      onSelectTab: vi.fn(),
      onResetAllEdits: vi.fn(),
      onApplyAutoTone: vi.fn(),
      onOpenExportModal: vi.fn(),
      onToggleMetadata: vi.fn(),
      onToggleLibraryDrawer: vi.fn(),
      onSetViewMode: vi.fn(),
      isGridMode: vi.fn().mockReturnValue(true),
      onGridNavigate: vi.fn(),
      onSelectAll: vi.fn(),
      onSetRating: vi.fn(),
      onTogglePick: vi.fn(),
      onToggleReject: vi.fn(),
      onUnflag: vi.fn(),
      onEnter: vi.fn(),
      onToggleCrop: vi.fn(),
      onTogglePixelPeep: vi.fn(),
      onRotate: vi.fn(),
      onToggleEyedropper: vi.fn(),
      onPeekOriginal: vi.fn(),
      onNavigate: vi.fn(),
      isCropActive: vi.fn().mockReturnValue(false),
    };
    const kb = new KeyboardShortcutController(actions);
    kb.bind();

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'g' }));
    expect(actions.onSetViewMode).toHaveBeenCalledWith('grid');

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'e' }));
    expect(actions.onSetViewMode).toHaveBeenCalledWith('loupe');

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'l' }));
    expect(actions.onToggleLibraryDrawer).toHaveBeenCalledTimes(1);

    window.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'ArrowDown', shiftKey: true }),
    );
    expect(actions.onGridNavigate).toHaveBeenCalledWith('down', true);

    window.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'a', metaKey: true }),
    );
    expect(actions.onSelectAll).toHaveBeenCalledTimes(1);

    // Shielded while typing inside #grid-search-input
    const searchInput = document.getElementById(
      'grid-search-input',
    ) as HTMLInputElement;
    searchInput.focus();
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'g' }));
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'l' }));
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight' }));
    expect(actions.onSetViewMode).toHaveBeenCalledTimes(2);
    expect(actions.onToggleLibraryDrawer).toHaveBeenCalledTimes(1);
    expect(actions.onGridNavigate).toHaveBeenCalledTimes(1);

    kb.unbind();
  });

  it('virtualizes large libraries and batches background metadata updates without reshuffling', () => {
    vi.useFakeTimers();
    const entries: PhotoFileEntry[] = Array.from({ length: 500 }, (_, i) => ({
      name: `IMG_${String(i).padStart(4, '0')}.RAF`,
      relativePath: `roll_${Math.floor(i / 100)}/IMG_${String(i).padStart(4, '0')}.RAF`,
    }));

    controller.setEntries(entries);
    expect(controller.getVisiblePaths().length).toBe(500);
    // Zero grid DOM nodes are built while Loupe mode is active
    expect(document.querySelectorAll('.grid-tile').length).toBe(0);

    controller.setViewMode('grid');
    const mountedCount = document.querySelectorAll('.grid-tile').length;
    expect(mountedCount).toBeGreaterThan(0);
    expect(mountedCount).toBeLessThanOrEqual(60);

    // Background EXIF discovery updates mounted tile badge/meta in place without reshuffling
    controller.updatePhotoMetadata(
      'roll_0/IMG_0002.RAF',
      {
        cameraMake: 'Sony',
        cameraModel: 'ILCE-7M4',
        rating: 5,
        takenTime: 999999,
      },
      false,
    );
    const tile2 = document.getElementById('grid-tile-2')!;
    expect(tile2.querySelector('.grid-tile-meta')?.textContent).toBe(
      'Sony ILCE-7M4',
    );
    expect(tile2.querySelector('.grid-badge-rating')?.textContent).toBe(
      '★★★★★',
    );
    expect(controller.getVisiblePaths()[0]).toBe('roll_0/IMG_0000.RAF');

    vi.advanceTimersByTime(300);
    expect(controller.getSidebarCounts().cameras.length).toBe(1);
    expect(controller.getVisiblePaths()[0]).toBe('roll_0/IMG_0000.RAF');
    vi.useRealTimers();
  });
});
