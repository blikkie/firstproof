import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  MobileChromeController,
  type MobileChromeDelegate,
} from '../controllers/MobileChromeController';

describe('MobileChromeController', () => {
  let controller: MobileChromeController;
  let delegate: MobileChromeDelegate;
  let onOriginalPeekChange: ReturnType<typeof vi.fn<(active: boolean) => void>>;
  let onLoadSampleShoot: ReturnType<typeof vi.fn<() => void>>;
  let onToggleMetadata: ReturnType<typeof vi.fn<() => void>>;
  let onRotate: ReturnType<typeof vi.fn<(deltaDeg: number) => void>>;
  let onOpenParityAudit: ReturnType<typeof vi.fn<() => void>>;

  let canvasWrapper: HTMLElement;
  let canvasOrigPill: HTMLButtonElement;
  let desktopPeekBtn: HTMLButtonElement;
  let overflowTrigger: HTMLButtonElement;
  let overflowMenu: HTMLElement;

  beforeEach(() => {
    document.body.innerHTML = `
      <div id="canvas-wrapper">
        <button id="btn-canvas-orig-peek" class="canvas-orig-pill" type="button" aria-pressed="false">ORIG</button>
      </div>
      <button id="btn-original-peek" type="button" aria-pressed="false">Original</button>
      <div id="mobile-overflow-wrapper">
        <button id="btn-mobile-overflow" type="button" aria-expanded="false"></button>
        <div id="mobile-overflow-menu" class="mobile-overflow-menu hidden" role="menu">
          <button id="menu-sample-photos" type="button" role="menuitem">Sample Shoot</button>
          <button id="menu-toggle-metadata" type="button" role="menuitem">Photo Info</button>
          <button id="menu-rotate-ccw" type="button" role="menuitem">Rotate 90° CCW</button>
          <button id="menu-rotate-cw" type="button" role="menuitem">Rotate 90° CW</button>
          <button id="menu-parity-audit" type="button" role="menuitem">Parity Audit</button>
        </div>
      </div>
    `;

    canvasWrapper = document.getElementById('canvas-wrapper') as HTMLElement;
    canvasOrigPill = document.getElementById(
      'btn-canvas-orig-peek',
    ) as HTMLButtonElement;
    desktopPeekBtn = document.getElementById(
      'btn-original-peek',
    ) as HTMLButtonElement;
    overflowTrigger = document.getElementById(
      'btn-mobile-overflow',
    ) as HTMLButtonElement;
    overflowMenu = document.getElementById(
      'mobile-overflow-menu',
    ) as HTMLElement;

    onOriginalPeekChange = vi.fn<(active: boolean) => void>();
    onLoadSampleShoot = vi.fn<() => void>();
    onToggleMetadata = vi.fn<() => void>();
    onRotate = vi.fn<(deltaDeg: number) => void>();
    onOpenParityAudit = vi.fn<() => void>();

    delegate = {
      onOriginalPeekChange,
      onLoadSampleShoot,
      onToggleMetadata,
      onRotate,
      onOpenParityAudit,
    };

    controller = new MobileChromeController(delegate);
    controller.bind();
  });

  afterEach(() => {
    controller.unbind();
    document.body.innerHTML = '';
    vi.restoreAllMocks();
  });

  it('activates Original Peek on ORIG pill pointerdown and releases on pointerup without bubbling to canvas', () => {
    const captureSpy = vi.fn();
    const releaseSpy = vi.fn();
    canvasOrigPill.setPointerCapture = captureSpy;
    canvasOrigPill.releasePointerCapture = releaseSpy;

    const wrapperDownSpy = vi.fn();
    canvasWrapper.addEventListener('pointerdown', wrapperDownSpy);

    const downEvt = new PointerEvent('pointerdown', {
      pointerId: 7,
      pointerType: 'touch',
      button: 0,
      bubbles: true,
      cancelable: true,
    });
    canvasOrigPill.dispatchEvent(downEvt);

    expect(wrapperDownSpy).not.toHaveBeenCalled();
    expect(captureSpy).toHaveBeenCalledWith(7);
    expect(controller.isPeeking()).toBe(true);
    expect(canvasOrigPill.classList.contains('active')).toBe(true);
    expect(canvasOrigPill.getAttribute('aria-pressed')).toBe('true');
    expect(onOriginalPeekChange).toHaveBeenCalledTimes(1);
    expect(onOriginalPeekChange).toHaveBeenLastCalledWith(true);

    // Non-matching pointerId up does not prematurely end active hold
    canvasOrigPill.dispatchEvent(
      new PointerEvent('pointerup', {
        pointerId: 99,
        pointerType: 'touch',
        bubbles: true,
      }),
    );
    expect(controller.isPeeking()).toBe(true);
    expect(onOriginalPeekChange).toHaveBeenCalledTimes(1);

    // Matching pointerId up ends hold cleanly
    canvasOrigPill.dispatchEvent(
      new PointerEvent('pointerup', {
        pointerId: 7,
        pointerType: 'touch',
        bubbles: true,
      }),
    );

    expect(releaseSpy).toHaveBeenCalledWith(7);
    expect(controller.isPeeking()).toBe(false);
    expect(canvasOrigPill.classList.contains('active')).toBe(false);
    expect(canvasOrigPill.getAttribute('aria-pressed')).toBe('false');
    expect(onOriginalPeekChange).toHaveBeenCalledTimes(2);
    expect(onOriginalPeekChange).toHaveBeenLastCalledWith(false);
  });

  it('resets ORIG peek idempotently on pointercancel, lostpointercapture, and window blur', () => {
    canvasOrigPill.setPointerCapture = vi.fn().mockImplementation(() => {
      throw new Error('NotFoundError');
    });

    // pointercancel
    canvasOrigPill.dispatchEvent(
      new PointerEvent('pointerdown', {
        pointerId: 1,
        pointerType: 'touch',
        bubbles: true,
        cancelable: true,
      }),
    );
    expect(controller.isPeeking()).toBe(true);
    canvasOrigPill.dispatchEvent(
      new PointerEvent('pointercancel', { pointerId: 1, bubbles: true }),
    );
    expect(controller.isPeeking()).toBe(false);
    expect(onOriginalPeekChange).toHaveBeenNthCalledWith(1, true);
    expect(onOriginalPeekChange).toHaveBeenNthCalledWith(2, false);

    // Repeated cancel does not double-fire
    canvasOrigPill.dispatchEvent(
      new PointerEvent('pointercancel', { pointerId: 1, bubbles: true }),
    );
    expect(onOriginalPeekChange).toHaveBeenCalledTimes(2);

    // lostpointercapture
    canvasOrigPill.dispatchEvent(
      new PointerEvent('pointerdown', {
        pointerId: 2,
        pointerType: 'touch',
        bubbles: true,
        cancelable: true,
      }),
    );
    canvasOrigPill.dispatchEvent(new Event('lostpointercapture'));
    expect(controller.isPeeking()).toBe(false);
    expect(onOriginalPeekChange).toHaveBeenCalledTimes(4);

    // window blur
    canvasOrigPill.dispatchEvent(
      new PointerEvent('pointerdown', {
        pointerId: 3,
        pointerType: 'touch',
        bubbles: true,
        cancelable: true,
      }),
    );
    window.dispatchEvent(new Event('blur'));
    expect(controller.isPeeking()).toBe(false);
    expect(onOriginalPeekChange).toHaveBeenCalledTimes(6);
  });

  it('ignores secondary mouse clicks and suppresses contextmenu on ORIG pill', () => {
    canvasOrigPill.dispatchEvent(
      new PointerEvent('pointerdown', {
        pointerId: 1,
        pointerType: 'mouse',
        button: 2,
        bubbles: true,
        cancelable: true,
      }),
    );
    expect(controller.isPeeking()).toBe(false);
    expect(onOriginalPeekChange).not.toHaveBeenCalled();

    const ctxEvt = new MouseEvent('contextmenu', { cancelable: true });
    const notCancelled = canvasOrigPill.dispatchEvent(ctxEvt);
    expect(notCancelled).toBe(false);
    expect(ctxEvt.defaultPrevented).toBe(true);
  });

  it('binds Pointer Events on the desktop #btn-original-peek button as well', () => {
    desktopPeekBtn.dispatchEvent(
      new PointerEvent('pointerdown', {
        pointerId: 11,
        pointerType: 'mouse',
        button: 0,
        bubbles: true,
        cancelable: true,
      }),
    );
    expect(controller.isPeeking()).toBe(true);
    expect(desktopPeekBtn.classList.contains('active')).toBe(true);
    expect(desktopPeekBtn.getAttribute('aria-pressed')).toBe('true');

    window.dispatchEvent(
      new PointerEvent('pointerup', { pointerId: 11, pointerType: 'mouse' }),
    );
    expect(controller.isPeeking()).toBe(false);
    expect(desktopPeekBtn.classList.contains('active')).toBe(false);
    expect(desktopPeekBtn.getAttribute('aria-pressed')).toBe('false');
  });

  it('toggles mobile overflow menu, dismisses on outside pointerdown, and routes all menu actions', () => {
    expect(controller.isOverflowMenuOpen()).toBe(false);
    expect(overflowMenu.classList.contains('hidden')).toBe(true);

    overflowTrigger.click();
    expect(controller.isOverflowMenuOpen()).toBe(true);
    expect(overflowMenu.classList.contains('hidden')).toBe(false);
    expect(overflowTrigger.classList.contains('active')).toBe(true);
    expect(overflowTrigger.getAttribute('aria-expanded')).toBe('true');

    // Tapping outside closes menu
    document.body.dispatchEvent(
      new PointerEvent('pointerdown', { pointerId: 1, bubbles: true }),
    );
    expect(controller.isOverflowMenuOpen()).toBe(false);
    expect(overflowMenu.classList.contains('hidden')).toBe(true);
    expect(overflowTrigger.getAttribute('aria-expanded')).toBe('false');

    // Clicking each item executes its action and closes the menu
    const clickMenuAction = (id: string) => {
      overflowTrigger.click();
      expect(controller.isOverflowMenuOpen()).toBe(true);
      (document.getElementById(id) as HTMLButtonElement).click();
      expect(controller.isOverflowMenuOpen()).toBe(false);
    };

    clickMenuAction('menu-sample-photos');
    expect(onLoadSampleShoot).toHaveBeenCalledTimes(1);

    clickMenuAction('menu-toggle-metadata');
    expect(onToggleMetadata).toHaveBeenCalledTimes(1);

    clickMenuAction('menu-rotate-ccw');
    expect(onRotate).toHaveBeenNthCalledWith(1, -90);

    clickMenuAction('menu-rotate-cw');
    expect(onRotate).toHaveBeenNthCalledWith(2, 90);

    clickMenuAction('menu-parity-audit');
    expect(onOpenParityAudit).toHaveBeenCalledTimes(1);
  });

  it('detaches all listeners on unbind', () => {
    controller.unbind();

    canvasOrigPill.dispatchEvent(
      new PointerEvent('pointerdown', {
        pointerId: 4,
        pointerType: 'touch',
        bubbles: true,
        cancelable: true,
      }),
    );
    overflowTrigger.click();

    expect(controller.isPeeking()).toBe(false);
    expect(controller.isOverflowMenuOpen()).toBe(false);
    expect(onOriginalPeekChange).not.toHaveBeenCalled();
  });
});
