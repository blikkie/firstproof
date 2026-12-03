import {
  type CurvePoint,
  type EvaluatedLut,
  type ToneCurvesPayload,
  WasmBridge,
} from './WasmBridge';

export class ToneCurveWidget {
  private static readonly TOUCH_DOUBLE_TAP_DELAY_MS = 300;
  private static readonly TOUCH_DOUBLE_TAP_NORM_DIST = 0.12;
  private static readonly TOUCH_TAP_SLOP_PX_SQ = 196;

  private canvas: HTMLCanvasElement;
  private ctx: CanvasRenderingContext2D | null;
  private channel: 'master' | 'red' | 'green' | 'blue' = 'master';
  private points: Record<string, CurvePoint[]> = {
    master: [
      { x: 0, y: 0 },
      { x: 1, y: 1 },
    ],
    red: [
      { x: 0, y: 0 },
      { x: 1, y: 1 },
    ],
    green: [
      { x: 0, y: 0 },
      { x: 1, y: 1 },
    ],
    blue: [
      { x: 0, y: 0 },
      { x: 1, y: 1 },
    ],
  };
  private onChange: () => void;
  private draggingIdx: number = -1;
  private activePointerId: number | null = null;
  private dragStartPos: { x: number; y: number } = { x: 0, y: 0 };
  private dragMovedMaxSq: number = 0;
  private lastTapTime: number = 0;
  private lastTapPos: { x: number; y: number } = { x: 0, y: 0 };
  private cleanupFns: Array<() => void> = [];

  constructor(canvas: HTMLCanvasElement, onChange: () => void) {
    this.canvas = canvas;
    this.ctx = canvas.getContext('2d');
    this.onChange = onChange;
    this.bindEvents();
    this.render();
  }

  public setChannel(ch: 'master' | 'red' | 'green' | 'blue') {
    this.channel = ch;
    this.render();
  }

  public getPoints(): ToneCurvesPayload {
    return this.points as unknown as ToneCurvesPayload;
  }

  public setPoints(points: ToneCurvesPayload) {
    if (points.master) this.points.master = [...points.master];
    if (points.red) this.points.red = [...points.red];
    if (points.green) this.points.green = [...points.green];
    if (points.blue) this.points.blue = [...points.blue];
    this.render();
  }

  public resetCurrentChannel() {
    this.points[this.channel] = [
      { x: 0, y: 0 },
      { x: 1, y: 1 },
    ];
    this.render();
    this.onChange();
  }

  public resetAllChannels() {
    this.points.master = [
      { x: 0, y: 0 },
      { x: 1, y: 1 },
    ];
    this.points.red = [
      { x: 0, y: 0 },
      { x: 1, y: 1 },
    ];
    this.points.green = [
      { x: 0, y: 0 },
      { x: 1, y: 1 },
    ];
    this.points.blue = [
      { x: 0, y: 0 },
      { x: 1, y: 1 },
    ];
    this.render();
    this.onChange();
  }

  private findNearestPoint(mx: number, my: number, hitRadius: number): number {
    const pts = this.points[this.channel];
    let bestIdx = -1;
    let bestDist = hitRadius;
    for (let i = 0; i < pts.length; i++) {
      const dist = Math.hypot(pts[i].x - mx, pts[i].y - my);
      if (dist < bestDist) {
        bestDist = dist;
        bestIdx = i;
      }
    }
    return bestIdx;
  }

  private resetOrDeletePoint(idx: number): void {
    const pts = this.points[this.channel];
    if (idx === 0) {
      pts[0].y = 0;
    } else if (idx === pts.length - 1) {
      pts[pts.length - 1].y = 1;
    } else {
      pts.splice(idx, 1);
    }
  }

  private bindEvents() {
    const onPointerDown = (e: PointerEvent) => {
      if (e.pointerType === 'mouse' && e.button !== 0) return;
      if (this.draggingIdx >= 0) return;

      const rect = this.canvas.getBoundingClientRect();
      if (rect.width <= 0 || rect.height <= 0) return;

      const mx = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
      const my = Math.max(
        0,
        Math.min(1, 1.0 - (e.clientY - rect.top) / rect.height),
      );
      const hitRadius = e.pointerType === 'touch' ? 0.12 : 0.08;
      const found = this.findNearestPoint(mx, my, hitRadius);

      if (e.pointerType === 'touch' && found >= 0) {
        const now = performance.now();
        const dt = now - this.lastTapTime;
        const dist = Math.hypot(mx - this.lastTapPos.x, my - this.lastTapPos.y);
        if (
          this.lastTapTime > 0 &&
          dt <= ToneCurveWidget.TOUCH_DOUBLE_TAP_DELAY_MS &&
          dist <= ToneCurveWidget.TOUCH_DOUBLE_TAP_NORM_DIST
        ) {
          this.lastTapTime = 0;
          this.resetOrDeletePoint(found);
          this.render();
          this.onChange();
          if (e.cancelable) {
            e.preventDefault();
          }
          return;
        }
      }

      const pts = this.points[this.channel];
      if (found >= 0) {
        this.draggingIdx = found;
      } else {
        pts.push({ x: mx, y: my });
        pts.sort((a, b) => a.x - b.x);
        this.draggingIdx = pts.findIndex((p) => Math.abs(p.x - mx) < 0.001);
        this.onChange();
      }

      this.activePointerId = e.pointerId;
      this.dragStartPos = { x: e.clientX, y: e.clientY };
      this.dragMovedMaxSq = 0;
      try {
        this.canvas.setPointerCapture(e.pointerId);
      } catch {
        // Ignore if pointer capture is unavailable on synthetic pointers
      }
      if (e.cancelable) {
        e.preventDefault();
      }
      this.render();
    };

    const onPointerMove = (e: PointerEvent) => {
      if (this.draggingIdx < 0) return;
      if (
        this.activePointerId !== null &&
        e.pointerId !== this.activePointerId
      ) {
        return;
      }

      const dx = e.clientX - this.dragStartPos.x;
      const dy = e.clientY - this.dragStartPos.y;
      const distSq = dx * dx + dy * dy;
      if (distSq > this.dragMovedMaxSq) {
        this.dragMovedMaxSq = distSq;
      }

      const rect = this.canvas.getBoundingClientRect();
      if (rect.width <= 0 || rect.height <= 0) return;

      let mx = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
      const my = Math.max(
        0,
        Math.min(1, 1.0 - (e.clientY - rect.top) / rect.height),
      );

      const pts = this.points[this.channel];
      if (this.draggingIdx === 0) mx = 0;
      if (this.draggingIdx === pts.length - 1) mx = 1;

      const draggedPt = pts[this.draggingIdx];
      draggedPt.x = mx;
      draggedPt.y = my;
      pts.sort((a, b) => a.x - b.x);
      this.draggingIdx = pts.indexOf(draggedPt);

      if (e.cancelable) {
        e.preventDefault();
      }
      this.render();
      this.onChange();
    };

    const endDrag = (e: PointerEvent | null, isCancel: boolean) => {
      if (this.draggingIdx < 0) return;
      if (
        e &&
        this.activePointerId !== null &&
        e.pointerId !== this.activePointerId
      ) {
        return;
      }

      const pid = this.activePointerId;
      if (pid !== null) {
        try {
          this.canvas.releasePointerCapture(pid);
        } catch {
          // Ignore if already released
        }
      }

      if (
        !isCancel &&
        e &&
        e.pointerType === 'touch' &&
        this.dragMovedMaxSq <= ToneCurveWidget.TOUCH_TAP_SLOP_PX_SQ
      ) {
        const rect = this.canvas.getBoundingClientRect();
        if (rect.width > 0 && rect.height > 0) {
          this.lastTapTime = performance.now();
          this.lastTapPos = {
            x: Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width)),
            y: Math.max(
              0,
              Math.min(1, 1.0 - (e.clientY - rect.top) / rect.height),
            ),
          };
        }
      }

      this.draggingIdx = -1;
      this.activePointerId = null;
      this.render();
    };

    const onPointerUp = (e: PointerEvent) => endDrag(e, false);
    const onPointerCancel = (e: PointerEvent) => endDrag(e, true);
    const onLostPointerCapture = () => endDrag(null, true);

    const onDblClick = (e: MouseEvent) => {
      const rect = this.canvas.getBoundingClientRect();
      if (rect.width <= 0 || rect.height <= 0) return;
      const mx = (e.clientX - rect.left) / rect.width;
      const my = 1.0 - (e.clientY - rect.top) / rect.height;
      const found = this.findNearestPoint(mx, my, 0.08);

      if (found >= 0) {
        this.resetOrDeletePoint(found);
        this.render();
        this.onChange();
      }
    };

    const onContextMenu = (e: MouseEvent) => {
      e.preventDefault();
      const rect = this.canvas.getBoundingClientRect();
      if (rect.width <= 0 || rect.height <= 0) return;
      const mx = (e.clientX - rect.left) / rect.width;
      const my = 1.0 - (e.clientY - rect.top) / rect.height;
      const pts = this.points[this.channel];
      const found = this.findNearestPoint(mx, my, 0.08);

      if (found > 0 && found < pts.length - 1) {
        pts.splice(found, 1);
        this.render();
        this.onChange();
      }
    };

    this.canvas.addEventListener('pointerdown', onPointerDown);
    window.addEventListener('pointermove', onPointerMove);
    window.addEventListener('pointerup', onPointerUp);
    window.addEventListener('pointercancel', onPointerCancel);
    this.canvas.addEventListener('lostpointercapture', onLostPointerCapture);
    this.canvas.addEventListener('dblclick', onDblClick);
    this.canvas.addEventListener('contextmenu', onContextMenu);

    this.cleanupFns.push(() => {
      this.canvas.removeEventListener('pointerdown', onPointerDown);
      window.removeEventListener('pointermove', onPointerMove);
      window.removeEventListener('pointerup', onPointerUp);
      window.removeEventListener('pointercancel', onPointerCancel);
      this.canvas.removeEventListener(
        'lostpointercapture',
        onLostPointerCapture,
      );
      this.canvas.removeEventListener('dblclick', onDblClick);
      this.canvas.removeEventListener('contextmenu', onContextMenu);
    });
  }

  public destroy(): void {
    this.draggingIdx = -1;
    this.activePointerId = null;
    for (const fn of this.cleanupFns) {
      fn();
    }
    this.cleanupFns = [];
  }

  public render() {
    const w = this.canvas.width;
    const h = this.canvas.height;
    const ctx = this.ctx;
    if (!ctx) return;

    ctx.clearRect(0, 0, w, h);

    // Grid lines
    ctx.strokeStyle = '#1e2433';
    ctx.lineWidth = 1;
    for (let i = 1; i < 4; i++) {
      const p = (i / 4) * w;
      ctx.beginPath();
      ctx.moveTo(p, 0);
      ctx.lineTo(p, h);
      ctx.stroke();
      ctx.beginPath();
      ctx.moveTo(0, p);
      ctx.lineTo(w, p);
      ctx.stroke();
    }
    // Diagonal reference
    ctx.strokeStyle = '#2a3245';
    ctx.beginPath();
    ctx.moveTo(0, h);
    ctx.lineTo(w, 0);
    ctx.stroke();

    // Draw active channel curve
    const pts = this.points[this.channel];
    const colors: Record<string, string> = {
      master: '#ffffff',
      red: '#ef4444',
      green: '#10b981',
      blue: '#3b82f6',
    };
    const strokeColor = colors[this.channel];

    // Evaluate exact WASM monotone cubic spline
    let lut: EvaluatedLut | null = null;
    try {
      const bridge = WasmBridge.getInstance();
      lut = bridge.evaluateCurves(this.getPoints());
    } catch (_) {}

    // 1. Ghost master curve if currently inspecting Red, Green, or Blue
    if (
      this.channel !== 'master' &&
      lut &&
      lut.master &&
      lut.master.length === 256
    ) {
      const masterSamples = lut.master;
      ctx.strokeStyle = 'rgba(255, 255, 255, 0.18)';
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      for (let i = 0; i < 256; i++) {
        const cx = (i / 255.0) * w;
        const cy = (1.0 - masterSamples[i]) * h;
        if (i === 0) ctx.moveTo(cx, cy);
        else ctx.lineTo(cx, cy);
      }
      ctx.stroke();
    }

    const samples = lut ? lut[this.channel] : null;

    // 2. Subtle under-curve gradient fill (matching macOS ToneCurveView)
    if (samples && samples.length === 256) {
      const grad = ctx.createLinearGradient(0, 0, 0, h);
      if (this.channel === 'master') {
        grad.addColorStop(0, 'rgba(255, 255, 255, 0.12)');
        grad.addColorStop(1, 'rgba(255, 255, 255, 0.01)');
      } else {
        grad.addColorStop(0, `${strokeColor}28`);
        grad.addColorStop(1, `${strokeColor}03`);
      }
      ctx.fillStyle = grad;
      ctx.beginPath();
      ctx.moveTo(0, h);
      for (let i = 0; i < 256; i++) {
        const cx = (i / 255.0) * w;
        const cy = (1.0 - samples[i]) * h;
        ctx.lineTo(cx, cy);
      }
      ctx.lineTo(w, h);
      ctx.closePath();
      ctx.fill();

      // 3. Active Channel Spline Line
      ctx.strokeStyle = strokeColor;
      ctx.lineWidth = 2;
      ctx.beginPath();
      for (let i = 0; i < 256; i++) {
        const cx = (i / 255.0) * w;
        const cy = (1.0 - samples[i]) * h;
        if (i === 0) ctx.moveTo(cx, cy);
        else ctx.lineTo(cx, cy);
      }
      ctx.stroke();
    } else {
      ctx.strokeStyle = strokeColor;
      ctx.lineWidth = 2;
      ctx.beginPath();
      for (let i = 0; i < pts.length; i++) {
        const cx = pts[i].x * w;
        const cy = (1.0 - pts[i].y) * h;
        if (i === 0) ctx.moveTo(cx, cy);
        else ctx.lineTo(cx, cy);
      }
      ctx.stroke();
    }

    // 4. Interactive Control Points
    for (let i = 0; i < pts.length; i++) {
      const cx = pts[i].x * w;
      const cy = (1.0 - pts[i].y) * h;
      const isDragged = i === this.draggingIdx;

      // Outer aura when dragged
      if (isDragged) {
        ctx.fillStyle =
          this.channel === 'master'
            ? 'rgba(255, 255, 255, 0.35)'
            : `${strokeColor}44`;
        ctx.beginPath();
        ctx.arc(cx, cy, 9, 0, Math.PI * 2);
        ctx.fill();
      }

      ctx.fillStyle = strokeColor;
      ctx.beginPath();
      ctx.arc(cx, cy, isDragged ? 5.5 : 4.5, 0, Math.PI * 2);
      ctx.fill();
      ctx.strokeStyle = '#000000';
      ctx.lineWidth = 1.5;
      ctx.stroke();
    }
  }
}
