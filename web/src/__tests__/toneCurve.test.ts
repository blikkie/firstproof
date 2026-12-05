import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ToneCurveWidget } from '../ToneCurveWidget';

describe('ToneCurveWidget Touch Pointer Events', () => {
  let canvas: HTMLCanvasElement;
  let onChange: ReturnType<typeof vi.fn<() => void>>;
  let widget: ToneCurveWidget;

  beforeEach(() => {
    canvas = document.createElement('canvas');
    canvas.width = 200;
    canvas.height = 200;
    document.body.appendChild(canvas);

    vi.spyOn(canvas, 'getContext').mockReturnValue(null);
    vi.spyOn(canvas, 'getBoundingClientRect').mockReturnValue({
      left: 0,
      top: 0,
      right: 200,
      bottom: 200,
      width: 200,
      height: 200,
      x: 0,
      y: 0,
      toJSON: () => {},
    } as DOMRect);

    onChange = vi.fn<() => void>();
    widget = new ToneCurveWidget(canvas, onChange);
  });

  afterEach(() => {
    widget.destroy();
    document.body.innerHTML = '';
    vi.restoreAllMocks();
  });

  const makePointer = (
    type: string,
    pointerId: number,
    clientX: number,
    clientY: number,
    pointerType = 'touch',
  ) =>
    new PointerEvent(type, {
      pointerId,
      pointerType,
      clientX,
      clientY,
      button: 0,
      bubbles: true,
      cancelable: true,
    });

  it('inserts a control point on touch pointerdown, captures pointer, and drags via pointermove', () => {
    const captureSpy = vi.fn();
    const releaseSpy = vi.fn();
    canvas.setPointerCapture = captureSpy;
    canvas.releasePointerCapture = releaseSpy;

    // Touch midpoint (100, 100) -> (0.5, 0.5)
    canvas.dispatchEvent(makePointer('pointerdown', 5, 100, 100));
    expect(captureSpy).toHaveBeenCalledWith(5);
    expect(onChange).toHaveBeenCalledTimes(1);

    // Drag up/right to (120, 60) -> (0.6, 0.7)
    window.dispatchEvent(makePointer('pointermove', 5, 120, 60));
    expect(onChange).toHaveBeenCalledTimes(2);
    const pts = widget.getPoints().master;
    expect(pts).toHaveLength(3);
    expect(pts[1].x).toBeCloseTo(0.6, 3);
    expect(pts[1].y).toBeCloseTo(0.7, 3);

    // Non-matching pointerup is ignored
    window.dispatchEvent(makePointer('pointerup', 99, 120, 60));
    expect(releaseSpy).not.toHaveBeenCalled();

    // Matching pointerup finishes drag and ignores subsequent moves
    window.dispatchEvent(makePointer('pointerup', 5, 120, 60));
    expect(releaseSpy).toHaveBeenCalledWith(5);

    window.dispatchEvent(makePointer('pointermove', 5, 160, 20));
    expect(widget.getPoints().master[1].x).toBeCloseTo(0.6, 3);
    expect(widget.getPoints().master[1].y).toBeCloseTo(0.7, 3);
  });

  it('pins endpoint x-coordinates at 0 and 1 during drag and recovers cleanly from pointercancel', () => {
    // Grab black-point endpoint at (0, 200) -> (0, 0)
    canvas.dispatchEvent(makePointer('pointerdown', 3, 2, 198));
    window.dispatchEvent(makePointer('pointermove', 3, 60, 150));

    let pts = widget.getPoints().master;
    expect(pts[0].x).toBe(0);
    expect(pts[0].y).toBeCloseTo(0.25, 3);

    window.dispatchEvent(makePointer('pointercancel', 3, 60, 150));

    // Dragging after pointercancel must not alter curve points
    window.dispatchEvent(makePointer('pointermove', 3, 80, 100));
    pts = widget.getPoints().master;
    expect(pts[0].y).toBeCloseTo(0.25, 3);
  });

  it('deletes interior points and resets endpoints on touch double-tap', () => {
    let now = 500;
    vi.spyOn(performance, 'now').mockImplementation(() => now);

    // Insert interior point via single touch tap
    canvas.dispatchEvent(makePointer('pointerdown', 1, 100, 80));
    window.dispatchEvent(makePointer('pointerup', 1, 100, 80));
    expect(widget.getPoints().master).toHaveLength(3);

    // Tap twice on the interior point to delete it
    now = 900;
    canvas.dispatchEvent(makePointer('pointerdown', 2, 100, 80));
    window.dispatchEvent(makePointer('pointerup', 2, 100, 80));
    now = 1050;
    canvas.dispatchEvent(makePointer('pointerdown', 3, 102, 82));
    expect(widget.getPoints().master).toHaveLength(2);

    // Raise black-point endpoint, then double-tap to reset to y = 0
    now = 1500;
    canvas.dispatchEvent(makePointer('pointerdown', 4, 0, 200));
    window.dispatchEvent(makePointer('pointermove', 4, 0, 140));
    window.dispatchEvent(makePointer('pointerup', 4, 0, 140));
    expect(widget.getPoints().master[0].y).toBeCloseTo(0.3, 3);

    now = 1600;
    canvas.dispatchEvent(makePointer('pointerdown', 5, 0, 140));
    window.dispatchEvent(makePointer('pointerup', 5, 0, 140));
    now = 1750;
    canvas.dispatchEvent(makePointer('pointerdown', 6, 1, 141));
    expect(widget.getPoints().master[0]).toEqual({ x: 0, y: 0 });
  });
});
