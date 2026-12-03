/**
 * CanvasViewportController
 *
 * Encapsulates the WebGL darkroom viewport geometry, pan/zoom state machine,
 * cursor-anchored trackpad pinch-to-zoom, multi-pointer touch pinch/pan/swipe,
 * 100% 1:1 sensor pixel peeping, and eyedropper color sampling.
 *
 * In accordance with First Proof Desktop Interaction principles:
 * - Pinch-to-zoom is strictly scoped to when the pointer hovers over the photo canvas.
 * - Cursor/centroid-anchored scaling ensures the feature under the fingers/cursor stays stationary.
 * - Outside the canvas (Inspector, filmstrip), native scrolling operates undisturbed.
 */

import type { EditSettingsPayload } from '../WasmBridge';

export interface CanvasViewportDelegate {
  onRender: () => void;
  onUpdateCropOverlay?: () => void;
  onSampleEyedropper?: (
    mode: 'wb' | 'white' | 'black',
    r: number,
    g: number,
    b: number,
  ) => void;
  onNavigate?: (direction: -1 | 1) => void;
  isCropActive: () => boolean;
  getEdits: () => EditSettingsPayload;
  getImageDimensions: () => {
    width: number;
    height: number;
    rawWidth?: number;
    rawHeight?: number;
  };
}

export class CanvasViewportController {
  private static readonly ZOOM_THRESHOLD = 1.01;
  private static readonly TAP_SLOP_PX = 14;
  private static readonly DOUBLE_TAP_MAX_DELAY_MS = 300;
  private static readonly DOUBLE_TAP_MAX_DISTANCE_PX = 36;
  private static readonly SWIPE_MIN_DISTANCE_PX = 64;
  private static readonly SWIPE_MAX_VERTICAL_RATIO = 0.75;
  private static readonly SWIPE_MAX_DURATION_MS = 600;

  private canvas: HTMLCanvasElement;
  private wrapper: HTMLElement;
  private zoomBadge: HTMLElement | null;
  private delegate: CanvasViewportDelegate;

  // Pan & Zoom state
  private zoomScale: number = 1.0;
  private panOffset: { x: number; y: number } = { x: 0, y: 0 };
  private isPanning: boolean = false;
  private panStartPos: { x: number; y: number } = { x: 0, y: 0 };
  private panStartOffset: { x: number; y: number } = { x: 0, y: 0 };

  // Unified multi-pointer touch gesture state
  private activePointers = new Map<number, { x: number; y: number }>();
  private isPinching: boolean = false;
  private hadMultiTouchInGesture: boolean = false;
  private prevPinchDistance: number = 0;
  private prevPinchCentroid: { x: number; y: number } | null = null;
  private primaryPointerId: number | null = null;
  private primaryPointerType: string = '';
  private primaryStartPos: { x: number; y: number } = { x: 0, y: 0 };
  private primaryStartTime: number = 0;
  private primaryMovedMaxSq: number = 0;
  private lastTapTime: number = 0;
  private lastTapPos: { x: number; y: number } = { x: 0, y: 0 };
  private lastTouchDoubleTapTime: number = -Infinity;
  private resizeObserver: ResizeObserver | null = null;

  // Eyedropper state
  private activeEyedropper: 'wb' | 'white' | 'black' | null = null;
  private btnWb: HTMLElement | null = null;
  private btnWhite: HTMLElement | null = null;
  private btnBlack: HTMLElement | null = null;

  // Bound listeners for cleanup
  private boundOnWheel: (e: WheelEvent) => void;
  private boundOnPointerDown: (e: PointerEvent) => void;
  private boundOnPointerMove: (e: PointerEvent) => void;
  private boundOnPointerUp: (e: PointerEvent) => void;
  private boundOnPointerCancel: (e: PointerEvent) => void;
  private boundOnDblClick: (e: MouseEvent) => void;
  private boundOnResize: () => void;
  private boundOnClick: (e: MouseEvent) => void;
  private boundOnZoomBadgeClick: () => void;
  private boundOnWbClick: () => void;
  private boundOnWhiteClick: () => void;
  private boundOnBlackClick: () => void;
  private isBound: boolean = false;

  constructor(
    canvas: HTMLCanvasElement,
    wrapper: HTMLElement,
    zoomBadge: HTMLElement | null,
    delegate: CanvasViewportDelegate,
  ) {
    this.canvas = canvas;
    this.wrapper = wrapper;
    this.zoomBadge = zoomBadge;
    this.delegate = delegate;

    this.btnWb = document.getElementById('btn-wb-eyedropper');
    this.btnWhite = document.getElementById('btn-white-point-picker');
    this.btnBlack = document.getElementById('btn-black-point-picker');

    this.boundOnWheel = (e) => this.handleWheel(e);
    this.boundOnPointerDown = (e) => this.handlePointerDown(e);
    this.boundOnPointerMove = (e) => this.handlePointerMove(e);
    this.boundOnPointerUp = (e) => this.handlePointerEnd(e, false);
    this.boundOnPointerCancel = (e) => this.handlePointerEnd(e, true);
    this.boundOnDblClick = (e) => this.handleDblClick(e);
    this.boundOnResize = () => this.handleResize();
    this.boundOnClick = (e) => this.handleClick(e);
    this.boundOnZoomBadgeClick = () => this.togglePixelPeep();
    this.boundOnWbClick = () => this.toggleEyedropper('wb');
    this.boundOnWhiteClick = () => this.toggleEyedropper('white');
    this.boundOnBlackClick = () => this.toggleEyedropper('black');
  }

  public bind(): void {
    if (this.isBound) return;

    // Wheel/Pinch listener strictly attached to wrapper with non-passive option to allow preventDefault
    this.wrapper.addEventListener('wheel', this.boundOnWheel, {
      passive: false,
    });
    this.canvas.addEventListener('pointerdown', this.boundOnPointerDown);
    this.canvas.addEventListener('dblclick', this.boundOnDblClick);
    this.canvas.addEventListener('click', this.boundOnClick);
    window.addEventListener('pointermove', this.boundOnPointerMove);
    window.addEventListener('pointerup', this.boundOnPointerUp);
    window.addEventListener('pointercancel', this.boundOnPointerCancel);
    window.addEventListener('resize', this.boundOnResize);

    if (typeof ResizeObserver !== 'undefined') {
      this.resizeObserver = new ResizeObserver(() => this.handleResize());
      this.resizeObserver.observe(this.wrapper);
    }

    this.zoomBadge?.addEventListener('click', this.boundOnZoomBadgeClick);
    this.btnWb?.addEventListener('click', this.boundOnWbClick);
    this.btnWhite?.addEventListener('click', this.boundOnWhiteClick);
    this.btnBlack?.addEventListener('click', this.boundOnBlackClick);

    this.isBound = true;
  }

  public unbind(): void {
    if (!this.isBound) return;
    this.wrapper.removeEventListener('wheel', this.boundOnWheel);
    this.canvas.removeEventListener('pointerdown', this.boundOnPointerDown);
    this.canvas.removeEventListener('dblclick', this.boundOnDblClick);
    this.canvas.removeEventListener('click', this.boundOnClick);
    window.removeEventListener('pointermove', this.boundOnPointerMove);
    window.removeEventListener('pointerup', this.boundOnPointerUp);
    window.removeEventListener('pointercancel', this.boundOnPointerCancel);
    window.removeEventListener('resize', this.boundOnResize);

    this.resizeObserver?.disconnect();
    this.resizeObserver = null;

    this.zoomBadge?.removeEventListener('click', this.boundOnZoomBadgeClick);
    this.btnWb?.removeEventListener('click', this.boundOnWbClick);
    this.btnWhite?.removeEventListener('click', this.boundOnWhiteClick);
    this.btnBlack?.removeEventListener('click', this.boundOnBlackClick);

    this.activePointers.clear();
    this.isPinching = false;
    this.hadMultiTouchInGesture = false;
    this.isPanning = false;
    this.prevPinchDistance = 0;
    this.prevPinchCentroid = null;
    this.primaryPointerId = null;

    this.isBound = false;
  }

  public getZoom(): number {
    return this.zoomScale;
  }

  public getPan(): { x: number; y: number } {
    return { ...this.panOffset };
  }

  public isPanningActive(): boolean {
    return this.isPanning;
  }

  public resetZoom(): void {
    this.zoomScale = 1.0;
    this.panOffset = { x: 0, y: 0 };
    this.updateZoomUI();
  }

  public setZoom(scale: number, pan?: { x: number; y: number }): void {
    this.zoomScale = Math.max(1.0, scale);
    if (pan) {
      this.panOffset = { ...pan };
    }
    this.clampPanOffset();
    this.updateZoomUI();
  }

  public getActiveEyedropper(): 'wb' | 'white' | 'black' | null {
    return this.activeEyedropper;
  }

  public clearEyedropper(): void {
    if (!this.activeEyedropper) return;
    this.activeEyedropper = null;
    this.wrapper.style.cursor = 'default';
    this.btnWb?.classList.remove('active');
    this.btnWhite?.classList.remove('active');
    this.btnBlack?.classList.remove('active');
  }

  public toggleEyedropper(mode: 'wb' | 'white' | 'black'): void {
    if (this.activeEyedropper === mode) {
      this.clearEyedropper();
    } else {
      this.activeEyedropper = mode;
      this.wrapper.style.cursor = 'crosshair';
      this.btnWb?.classList.toggle('active', mode === 'wb');
      this.btnWhite?.classList.toggle('active', mode === 'white');
      this.btnBlack?.classList.toggle('active', mode === 'black');
    }
  }

  /**
   * Computes the 1:1 sensor-to-screen pixel ratio for 100% pixel peeping.
   */
  public getZoomScale100(): number {
    const edits = this.delegate.getEdits();
    const dims = this.delegate.getImageDimensions();
    const isOrthogonal = edits.rotation === 90 || edits.rotation === 270;
    const sensorW = isOrthogonal
      ? dims.rawHeight || dims.height || 1920
      : dims.rawWidth || dims.width || 1920;
    const sensorH = isOrthogonal
      ? dims.rawWidth || dims.width || 1920
      : dims.rawHeight || dims.height || 1080;
    const imgAspect = sensorW / Math.max(sensorH, 1);

    const viewW = this.wrapper?.clientWidth || 800;
    const viewH = this.wrapper?.clientHeight || 600;
    const viewAspect = viewW / Math.max(viewH, 1);

    let baseQuadW: number;
    if (viewAspect > imgAspect) {
      baseQuadW = viewH * imgAspect;
    } else {
      baseQuadW = viewW;
    }

    const scale = sensorW / Math.max(baseQuadW, 1);
    return Math.max(1.5, Math.min(10.0, scale));
  }

  /**
   * Toggles between standard Fit view and 100% 1:1 sensor pixel peeping.
   */
  public togglePixelPeep(clientX?: number, clientY?: number): void {
    if (this.delegate.isCropActive()) return;

    if (this.zoomScale > CanvasViewportController.ZOOM_THRESHOLD) {
      // Return to fit
      this.resetZoom();
    } else {
      // Zoom to 100% 1:1 sensor view
      const targetScale = this.getZoomScale100();
      this.zoomScale = targetScale;

      if (clientX !== undefined && clientY !== undefined) {
        const rect = this.wrapper.getBoundingClientRect();
        if (rect.width > 0 && rect.height > 0) {
          const ndcX = ((clientX - rect.left) / rect.width) * 2.0 - 1.0;
          const ndcY = -(((clientY - rect.top) / rect.height) * 2.0 - 1.0);
          this.panOffset = {
            x: ndcX * (1.0 - targetScale),
            y: ndcY * (1.0 - targetScale),
          };
          this.clampPanOffset();
        } else {
          this.panOffset = { x: 0, y: 0 };
        }
      } else {
        this.panOffset = { x: 0, y: 0 };
      }
    }

    this.updateZoomUI();
    this.delegate.onRender();
  }

  /**
   * Clamps panOffset so the photo quad does not pan completely off-screen.
   */
  public clampPanOffset(): void {
    const edits = this.delegate.getEdits();
    const dims = this.delegate.getImageDimensions();
    const isOrthogonal = edits.rotation === 90 || edits.rotation === 270;
    const origW = isOrthogonal ? dims.height || 1920 : dims.width || 1920;
    const origH = isOrthogonal ? dims.width || 1920 : dims.height || 1080;
    const cropActive = this.delegate.isCropActive();
    const cL = cropActive ? 0.0 : (edits.crop_left ?? 0.0);
    const cT = cropActive ? 0.0 : (edits.crop_top ?? 0.0);
    const cR = cropActive ? 1.0 : (edits.crop_right ?? 1.0);
    const cB = cropActive ? 1.0 : (edits.crop_bottom ?? 1.0);
    const dispW = Math.max(1, origW * (cR - cL));
    const dispH = Math.max(1, origH * (cB - cT));
    const imgAspect = dispW / dispH;

    const viewW = this.wrapper?.clientWidth || 800;
    const viewH = this.wrapper?.clientHeight || 600;
    const viewAspect = viewW / Math.max(viewH, 1);

    let fitScaleX = 1.0;
    let fitScaleY = 1.0;
    if (viewAspect > imgAspect) {
      fitScaleY = 1.0;
      fitScaleX = (viewH * imgAspect) / Math.max(viewW, 1);
    } else {
      fitScaleX = 1.0;
      fitScaleY = viewW / imgAspect / Math.max(viewH, 1);
    }

    const effW = fitScaleX * this.zoomScale;
    const effH = fitScaleY * this.zoomScale;
    const maxPanX = Math.max(0, effW - 1.0);
    const maxPanY = Math.max(0, effH - 1.0);

    this.panOffset.x = Math.max(-maxPanX, Math.min(maxPanX, this.panOffset.x));
    this.panOffset.y = Math.max(-maxPanY, Math.min(maxPanY, this.panOffset.y));
  }

  public updateZoomUI(): void {
    if (this.zoomBadge) {
      if (this.zoomScale <= CanvasViewportController.ZOOM_THRESHOLD) {
        this.zoomBadge.innerText = 'Fit';
        this.zoomBadge.classList.remove('zoomed');
      } else {
        this.zoomBadge.innerText = `${Math.round(this.zoomScale * 100)}%`;
        this.zoomBadge.classList.add('zoomed');
      }
    }
    this.canvas.style.cursor =
      this.zoomScale > CanvasViewportController.ZOOM_THRESHOLD
        ? 'grab'
        : 'default';
  }

  public updateCanvasDimensions(): void {
    if (this.wrapper.clientWidth <= 0 || this.wrapper.clientHeight <= 0) return;
    const dpr = window.devicePixelRatio || 1;
    const w = Math.round(this.wrapper.clientWidth * dpr);
    const h = Math.round(this.wrapper.clientHeight * dpr);
    if (this.canvas.width !== w || this.canvas.height !== h) {
      this.canvas.width = w;
      this.canvas.height = h;
    }
  }

  // --- Private Event Handlers ---

  private getPinchMetrics(): {
    distance: number;
    centroid: { x: number; y: number };
  } | null {
    if (this.activePointers.size < 2) return null;
    const iter = this.activePointers.values();
    const p1 = iter.next().value;
    const p2 = iter.next().value;
    if (!p1 || !p2) return null;
    const dx = p2.x - p1.x;
    const dy = p2.y - p1.y;
    return {
      distance: Math.hypot(dx, dy),
      centroid: { x: (p1.x + p2.x) * 0.5, y: (p1.y + p2.y) * 0.5 },
    };
  }

  private handleWheel(e: WheelEvent): void {
    if (this.delegate.isCropActive()) return;

    // Trackpad pinch sends e.ctrlKey=true. Alt/Meta + wheel also zooms.
    const isPinch = e.ctrlKey;
    const isModifierZoom = e.altKey || e.metaKey;

    if (!isPinch && !isModifierZoom) {
      // Normal wheel over canvas: let native gestures or passive scroll through if needed,
      // or ignore so users don't accidentally zoom when hovering across the canvas.
      return;
    }

    e.preventDefault();
    e.stopPropagation();

    const rect = this.wrapper.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;

    // Cursor position in NDC [-1, 1] relative to center
    const cursorNdcX = ((e.clientX - rect.left) / rect.width) * 2.0 - 1.0;
    const cursorNdcY = -(((e.clientY - rect.top) / rect.height) * 2.0 - 1.0);

    // Continuous exponential zoom factor
    const zoomFactor = isPinch
      ? Math.exp(-e.deltaY * 0.01)
      : Math.exp(-e.deltaY * 0.002);

    const oldScale = this.zoomScale;
    const target100 = this.getZoomScale100();
    const maxScale = Math.max(16.0, target100 * 8.0);
    const newScale = Math.min(Math.max(oldScale * zoomFactor, 1.0), maxScale);

    if (Math.abs(newScale - oldScale) < 0.001) return;

    if (newScale <= CanvasViewportController.ZOOM_THRESHOLD) {
      this.resetZoom();
    } else {
      // Exact cursor anchoring invariant:
      // P_new = cursorNdc - (cursorNdc - P_old) * (newScale / oldScale)
      const ratio = newScale / oldScale;
      this.panOffset.x = cursorNdcX - (cursorNdcX - this.panOffset.x) * ratio;
      this.panOffset.y = cursorNdcY - (cursorNdcY - this.panOffset.y) * ratio;
      this.zoomScale = newScale;
      this.clampPanOffset();
      this.updateZoomUI();
    }

    this.delegate.onRender();
  }

  private handlePointerDown(e: PointerEvent): void {
    if (this.activeEyedropper) return;
    if (this.delegate.isCropActive()) return;
    if (e.pointerType === 'mouse' && e.button !== 0) return;

    this.activePointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    try {
      this.canvas.setPointerCapture(e.pointerId);
    } catch {
      // Synthetic events or transient touch engines may throw NotFoundError
    }

    if (this.activePointers.size >= 2) {
      this.isPinching = true;
      this.hadMultiTouchInGesture = true;
      this.isPanning = false;
      const metrics = this.getPinchMetrics();
      if (metrics) {
        this.prevPinchDistance = metrics.distance;
        this.prevPinchCentroid = metrics.centroid;
      }
      if (e.cancelable) {
        e.preventDefault();
      }
      return;
    }

    this.hadMultiTouchInGesture = false;
    this.primaryPointerId = e.pointerId;
    this.primaryPointerType = e.pointerType || '';
    this.primaryStartPos = { x: e.clientX, y: e.clientY };
    this.primaryStartTime = performance.now();
    this.primaryMovedMaxSq = 0;

    if (this.zoomScale > CanvasViewportController.ZOOM_THRESHOLD) {
      this.isPanning = true;
      this.panStartPos = { x: e.clientX, y: e.clientY };
      this.panStartOffset = { ...this.panOffset };
      this.canvas.style.cursor = 'grabbing';
      if (e.cancelable) {
        e.preventDefault();
      }
    }
  }

  private handlePointerMove(e: PointerEvent): void {
    if (!this.activePointers.has(e.pointerId)) return;
    this.activePointers.set(e.pointerId, { x: e.clientX, y: e.clientY });

    if (e.pointerId === this.primaryPointerId) {
      const dx = e.clientX - this.primaryStartPos.x;
      const dy = e.clientY - this.primaryStartPos.y;
      const distSq = dx * dx + dy * dy;
      if (distSq > this.primaryMovedMaxSq) {
        this.primaryMovedMaxSq = distSq;
      }
    }

    if (this.isPinching && this.activePointers.size >= 2) {
      const metrics = this.getPinchMetrics();
      const rect = this.wrapper.getBoundingClientRect();
      if (
        metrics &&
        this.prevPinchDistance > 1 &&
        metrics.distance > 1 &&
        this.prevPinchCentroid &&
        rect.width > 0 &&
        rect.height > 0
      ) {
        const oldScale = this.zoomScale;
        const target100 = this.getZoomScale100();
        const maxScale = Math.max(16.0, target100 * 8.0);
        const factor = metrics.distance / this.prevPinchDistance;
        const newScale = Math.min(Math.max(oldScale * factor, 1.0), maxScale);

        const prevNdcX =
          ((this.prevPinchCentroid.x - rect.left) / rect.width) * 2.0 - 1.0;
        const prevNdcY = -(
          ((this.prevPinchCentroid.y - rect.top) / rect.height) * 2.0 -
          1.0
        );
        const currNdcX =
          ((metrics.centroid.x - rect.left) / rect.width) * 2.0 - 1.0;
        const currNdcY = -(
          ((metrics.centroid.y - rect.top) / rect.height) * 2.0 -
          1.0
        );

        if (newScale <= CanvasViewportController.ZOOM_THRESHOLD) {
          this.resetZoom();
        } else {
          const ratio = newScale / oldScale;
          this.panOffset.x = currNdcX - (prevNdcX - this.panOffset.x) * ratio;
          this.panOffset.y = currNdcY - (prevNdcY - this.panOffset.y) * ratio;
          this.zoomScale = newScale;
          this.clampPanOffset();
          this.updateZoomUI();
        }
        this.delegate.onRender();
      }

      if (metrics) {
        this.prevPinchDistance = metrics.distance;
        this.prevPinchCentroid = metrics.centroid;
      }
      if (e.cancelable) {
        e.preventDefault();
      }
      return;
    }

    if (
      this.isPanning &&
      e.pointerId === this.primaryPointerId &&
      this.zoomScale > CanvasViewportController.ZOOM_THRESHOLD
    ) {
      const rect = this.wrapper.getBoundingClientRect();
      if (rect.width > 0 && rect.height > 0) {
        const prevX = this.panOffset.x;
        const prevY = this.panOffset.y;
        const dx = (e.clientX - this.panStartPos.x) / (rect.width / 2);
        const dy = -((e.clientY - this.panStartPos.y) / (rect.height / 2));
        this.panOffset.x = this.panStartOffset.x + dx;
        this.panOffset.y = this.panStartOffset.y + dy;
        this.clampPanOffset();
        if (this.panOffset.x !== prevX || this.panOffset.y !== prevY) {
          this.delegate.onRender();
        }
      }
      if (e.cancelable) {
        e.preventDefault();
      }
    }
  }

  private handlePointerEnd(e: PointerEvent, isCancel: boolean): void {
    if (!this.activePointers.has(e.pointerId)) return;
    this.activePointers.delete(e.pointerId);
    try {
      this.canvas.releasePointerCapture(e.pointerId);
    } catch {
      // Ignore if already released
    }

    if (this.activePointers.size < 2) {
      this.isPinching = false;
      this.prevPinchDistance = 0;
      this.prevPinchCentroid = null;
    }

    if (this.activePointers.size === 1) {
      const remaining = this.activePointers.entries().next().value;
      if (remaining) {
        const [remId, remPos] = remaining;
        this.primaryPointerId = remId;
        if (this.zoomScale > CanvasViewportController.ZOOM_THRESHOLD) {
          this.isPanning = true;
          this.panStartPos = { ...remPos };
          this.panStartOffset = { ...this.panOffset };
        } else {
          this.isPanning = false;
        }
      }
      return;
    }

    // All pointers lifted
    this.isPanning = false;
    this.canvas.style.cursor =
      this.zoomScale > CanvasViewportController.ZOOM_THRESHOLD
        ? 'grab'
        : 'default';

    if (
      !isCancel &&
      !this.hadMultiTouchInGesture &&
      e.pointerId === this.primaryPointerId &&
      this.primaryPointerType === 'touch'
    ) {
      const dx = e.clientX - this.primaryStartPos.x;
      const dy = e.clientY - this.primaryStartPos.y;
      const now = performance.now();
      const dt = now - this.primaryStartTime;
      const slopSq =
        CanvasViewportController.TAP_SLOP_PX *
        CanvasViewportController.TAP_SLOP_PX;

      if (this.primaryMovedMaxSq <= slopSq) {
        const sinceLastTap = now - this.lastTapTime;
        const tapDist = Math.hypot(
          e.clientX - this.lastTapPos.x,
          e.clientY - this.lastTapPos.y,
        );
        if (
          this.lastTapTime > 0 &&
          sinceLastTap <= CanvasViewportController.DOUBLE_TAP_MAX_DELAY_MS &&
          tapDist <= CanvasViewportController.DOUBLE_TAP_MAX_DISTANCE_PX
        ) {
          this.lastTapTime = 0;
          this.lastTouchDoubleTapTime = now;
          this.togglePixelPeep(e.clientX, e.clientY);
        } else {
          this.lastTapTime = now;
          this.lastTapPos = { x: e.clientX, y: e.clientY };
        }
      } else if (
        this.zoomScale <= CanvasViewportController.ZOOM_THRESHOLD &&
        dt <= CanvasViewportController.SWIPE_MAX_DURATION_MS &&
        Math.abs(dx) >= CanvasViewportController.SWIPE_MIN_DISTANCE_PX &&
        Math.abs(dy) <=
          Math.abs(dx) * CanvasViewportController.SWIPE_MAX_VERTICAL_RATIO
      ) {
        this.lastTapTime = 0;
        this.delegate.onNavigate?.(dx < 0 ? 1 : -1);
      }
    }

    this.primaryPointerId = null;
    this.hadMultiTouchInGesture = false;
  }

  private handleDblClick(e: MouseEvent): void {
    if (this.delegate.isCropActive()) return;
    if (performance.now() - this.lastTouchDoubleTapTime < 400) return;
    this.togglePixelPeep(e.clientX, e.clientY);
  }

  private handleResize(): void {
    this.updateCanvasDimensions();
    this.clampPanOffset();
    this.delegate.onRender();
    if (this.delegate.isCropActive() && this.delegate.onUpdateCropOverlay) {
      this.delegate.onUpdateCropOverlay();
    }
  }

  private handleClick(e: MouseEvent): void {
    if (!this.activeEyedropper) return;
    const mode = this.activeEyedropper;

    const rect = this.canvas.getBoundingClientRect();
    const x = Math.floor(
      (e.clientX - rect.left) * (this.canvas.width / rect.width),
    );
    const y = Math.floor(
      (e.clientY - rect.top) * (this.canvas.height / rect.height),
    );

    const gl = this.canvas.getContext('webgl2') as WebGL2RenderingContext;
    if (gl) {
      const pixels = new Uint8Array(4);
      const glY = this.canvas.height - y - 1;
      gl.readPixels(x, glY, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      const [r, g, b] = [pixels[0] / 255, pixels[1] / 255, pixels[2] / 255];

      if (this.delegate.onSampleEyedropper) {
        this.delegate.onSampleEyedropper(mode, r, g, b);
      }
    }

    this.clearEyedropper();
  }
}
