/**
 * MobileChromeController
 *
 * Manages responsive darkroom chrome and Pointer-Event original-peek hold state:
 * - Floating canvas `ORIG` hold pill (`#btn-canvas-orig-peek`) & desktop header peek button (`#btn-original-peek`)
 * - Compact mobile `⋯` overflow menu (`#mobile-overflow-wrapper`, `#btn-mobile-overflow`, `#mobile-overflow-menu`)
 */

export interface MobileChromeDelegate {
  onOriginalPeekChange: (active: boolean) => void;
  onLoadSampleShoot: () => void;
  onToggleMetadata: () => void;
  onToggleLibraryDrawer?: () => void;
  onToggleViewMode?: () => void;
  onRotate: (deltaDeg: number) => void;
  onOpenParityAudit?: () => void;
}

interface PeekButtonBinding {
  el: HTMLElement;
  onPointerDown: (e: PointerEvent) => void;
  onPointerUp: (e: PointerEvent) => void;
  onPointerCancel: (e: PointerEvent) => void;
  onLostPointerCapture: () => void;
  onContextMenu: (e: Event) => void;
}

export class MobileChromeController {
  private delegate: MobileChromeDelegate;
  private isBound = false;

  // Original-peek pointer state
  private peekBindings: PeekButtonBinding[] = [];
  private activePeekButton: HTMLElement | null = null;
  private activePeekPointerId: number | null = null;
  private isPeekActive = false;

  // Mobile overflow menu elements & state
  private overflowWrapper: HTMLElement | null = null;
  private overflowTrigger: HTMLElement | null = null;
  private overflowMenu: HTMLElement | null = null;
  private overflowOpen = false;

  // Listener cleanup callbacks
  private cleanupFns: Array<() => void> = [];

  constructor(delegate: MobileChromeDelegate) {
    this.delegate = delegate;
  }

  public bind(): void {
    if (this.isBound) return;

    this.bindPeekButton(document.getElementById('btn-canvas-orig-peek'));
    this.bindPeekButton(document.getElementById('btn-original-peek'));

    const onWindowPointerUp = (e: PointerEvent) => this.endPeek(e.pointerId);
    const onWindowPointerCancel = (e: PointerEvent) =>
      this.endPeek(e.pointerId);
    const onWindowBlur = () => this.cancelPeek();

    window.addEventListener('pointerup', onWindowPointerUp);
    window.addEventListener('pointercancel', onWindowPointerCancel);
    window.addEventListener('blur', onWindowBlur);
    this.cleanupFns.push(() => {
      window.removeEventListener('pointerup', onWindowPointerUp);
      window.removeEventListener('pointercancel', onWindowPointerCancel);
      window.removeEventListener('blur', onWindowBlur);
    });

    this.overflowWrapper = document.getElementById('mobile-overflow-wrapper');
    this.overflowTrigger = document.getElementById('btn-mobile-overflow');
    this.overflowMenu = document.getElementById('mobile-overflow-menu');

    if (this.overflowTrigger) {
      const onTriggerClick = (e: MouseEvent) => {
        e.stopPropagation();
        this.toggleOverflowMenu();
      };
      this.overflowTrigger.addEventListener('click', onTriggerClick);
      this.cleanupFns.push(() => {
        this.overflowTrigger?.removeEventListener('click', onTriggerClick);
      });
    }

    const menuItems: Array<[string, () => void]> = [
      ['menu-toggle-library', () => this.delegate.onToggleLibraryDrawer?.()],
      ['menu-toggle-grid', () => this.delegate.onToggleViewMode?.()],
      ['menu-sample-photos', () => this.delegate.onLoadSampleShoot()],
      ['menu-toggle-metadata', () => this.delegate.onToggleMetadata()],
      ['menu-rotate-ccw', () => this.delegate.onRotate(-90)],
      ['menu-rotate-cw', () => this.delegate.onRotate(90)],
      ['menu-parity-audit', () => this.delegate.onOpenParityAudit?.()],
    ];

    for (const [id, action] of menuItems) {
      const itemEl = document.getElementById(id);
      if (!itemEl) continue;
      const onItemClick = () => {
        this.closeOverflowMenu();
        action();
      };
      itemEl.addEventListener('click', onItemClick);
      this.cleanupFns.push(() => {
        itemEl.removeEventListener('click', onItemClick);
      });
    }

    const onDocumentPointerDown = (e: PointerEvent) => {
      if (!this.overflowOpen) return;
      const target = e.target as Node | null;
      if (
        this.overflowWrapper &&
        target &&
        this.overflowWrapper.contains(target)
      ) {
        return;
      }
      this.closeOverflowMenu();
    };
    document.addEventListener('pointerdown', onDocumentPointerDown);
    this.cleanupFns.push(() => {
      document.removeEventListener('pointerdown', onDocumentPointerDown);
    });

    this.isBound = true;
  }

  public unbind(): void {
    if (!this.isBound) return;
    this.cancelPeek();
    this.closeOverflowMenu();

    for (const binding of this.peekBindings) {
      binding.el.removeEventListener('pointerdown', binding.onPointerDown);
      binding.el.removeEventListener('pointerup', binding.onPointerUp);
      binding.el.removeEventListener('pointercancel', binding.onPointerCancel);
      binding.el.removeEventListener(
        'lostpointercapture',
        binding.onLostPointerCapture,
      );
      binding.el.removeEventListener('contextmenu', binding.onContextMenu);
    }
    this.peekBindings = [];

    for (const cleanup of this.cleanupFns) {
      cleanup();
    }
    this.cleanupFns = [];

    this.overflowWrapper = null;
    this.overflowTrigger = null;
    this.overflowMenu = null;
    this.isBound = false;
  }

  public isPeeking(): boolean {
    return this.isPeekActive;
  }

  public cancelPeek(): void {
    this.endPeek();
  }

  public isOverflowMenuOpen(): boolean {
    return this.overflowOpen;
  }

  public toggleOverflowMenu(force?: boolean): void {
    const nextOpen = force !== undefined ? force : !this.overflowOpen;
    this.overflowOpen = nextOpen;
    this.overflowMenu?.classList.toggle('hidden', !nextOpen);
    this.overflowTrigger?.classList.toggle('active', nextOpen);
    this.overflowTrigger?.setAttribute('aria-expanded', String(nextOpen));
  }

  public closeOverflowMenu(): void {
    if (!this.overflowOpen) return;
    this.toggleOverflowMenu(false);
  }

  private bindPeekButton(el: HTMLElement | null): void {
    if (!el) return;

    const onPointerDown = (e: PointerEvent) => {
      if (e.pointerType === 'mouse' && e.button !== 0) return;
      if (e.cancelable) {
        e.preventDefault();
      }
      e.stopPropagation();

      if (this.isPeekActive) return;

      try {
        el.setPointerCapture(e.pointerId);
      } catch {
        // Pointer capture can throw InvalidStateError/NotFoundError on synthetic or transient pointers
      }

      this.activePeekButton = el;
      this.activePeekPointerId = e.pointerId;
      this.isPeekActive = true;
      el.classList.add('active');
      el.setAttribute('aria-pressed', 'true');
      this.delegate.onOriginalPeekChange(true);
    };

    const onPointerUp = (e: PointerEvent) => {
      this.endPeek(e.pointerId);
    };

    const onPointerCancel = (e: PointerEvent) => {
      this.endPeek(e.pointerId);
    };

    const onLostPointerCapture = () => {
      this.endPeek();
    };

    const onContextMenu = (e: Event) => {
      e.preventDefault();
    };

    el.addEventListener('pointerdown', onPointerDown);
    el.addEventListener('pointerup', onPointerUp);
    el.addEventListener('pointercancel', onPointerCancel);
    el.addEventListener('lostpointercapture', onLostPointerCapture);
    el.addEventListener('contextmenu', onContextMenu);

    this.peekBindings.push({
      el,
      onPointerDown,
      onPointerUp,
      onPointerCancel,
      onLostPointerCapture,
      onContextMenu,
    });
  }

  private endPeek(pointerId?: number): void {
    if (!this.isPeekActive) return;
    if (
      pointerId !== undefined &&
      this.activePeekPointerId !== null &&
      pointerId !== this.activePeekPointerId
    ) {
      return;
    }

    const btn = this.activePeekButton;
    const pid = this.activePeekPointerId;

    if (btn && pid !== null) {
      try {
        btn.releasePointerCapture(pid);
      } catch {
        // Ignore if pointer capture was already released
      }
    }

    this.activePeekButton = null;
    this.activePeekPointerId = null;
    this.isPeekActive = false;

    if (btn) {
      btn.classList.remove('active');
      btn.setAttribute('aria-pressed', 'false');
    }

    this.delegate.onOriginalPeekChange(false);
  }
}
