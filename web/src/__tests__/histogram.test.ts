import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { HistogramWidget } from '../HistogramWidget';
import type { EvHistogramRecord } from '../WasmBridge';

describe('HistogramWidget (Sensitometric EV Zone Histogram Parity)', () => {
  let container: HTMLElement;
  let widget: HistogramWidget;
  let onToggleClippingOverlay: ReturnType<typeof vi.fn<() => void>>;
  let onToggleCollapse: ReturnType<typeof vi.fn<(collapsed: boolean) => void>>;

  const mockRecord: EvHistogramRecord = {
    bins_luminance: new Array(120).fill(0.1),
    bins_r: new Array(120).fill(0.08),
    bins_g: new Array(120).fill(0.12),
    bins_b: new Array(120).fill(0.05),
    shadow_clip_percent: 1.5,
    sensor_clip_percent: 2.1,
    display_rolloff_percent: 5.6,
    ev_min: -8.0,
    ev_max: 4.0,
    num_bins: 120,
  };

  beforeEach(() => {
    container = document.createElement('div');
    document.body.appendChild(container);

    onToggleClippingOverlay = vi.fn<() => void>();
    onToggleCollapse = vi.fn<(collapsed: boolean) => void>();

    widget = new HistogramWidget(container, {
      onToggleClippingOverlay,
      onToggleCollapse,
    });
  });

  afterEach(() => {
    document.body.innerHTML = '';
    vi.restoreAllMocks();
  });

  it('renders the 2-line header, graph canvas, and 2-line scale legend skeleton', () => {
    expect(container.classList.contains('histogram-card')).toBe(true);
    expect(container.querySelector('.histogram-header-line1')).not.toBeNull();
    expect(container.querySelector('.histogram-header-line2')).not.toBeNull();
    expect(container.querySelector('.histogram-canvas')).not.toBeNull();
    expect(container.querySelector('.histogram-scale-legend')).not.toBeNull();

    const title = container.querySelector('#histogram-title-readout');
    expect(title?.textContent?.trim()).toBe('HISTOGRAM (EV)');

    const scaleStops = container.querySelectorAll('.scale-stop');
    expect(scaleStops.length).toBe(3);
    expect(scaleStops[0].textContent).toContain('−8 EV');
    expect(scaleStops[1].textContent).toContain('0 EV (18%)');
    expect(scaleStops[2].textContent).toContain('+4 EV');

    const scaleZones = container.querySelectorAll('.scale-zone');
    expect(scaleZones.length).toBe(3);
    expect(scaleZones[0].textContent).toContain('Zone 0');
    expect(scaleZones[1].textContent).toContain('Zone V');
    expect(scaleZones[2].textContent).toContain('Zone VIII+');
  });

  it('updates telemetry badges and rolloff tag when a record is provided', () => {
    widget.setRecord(mockRecord);

    const shadowVal = container.querySelector('#hist-shadow-val');
    expect(shadowVal?.textContent).toBe('Floor 1.5%');

    const sensorVal = container.querySelector('#hist-sensor-val');
    expect(sensorVal?.textContent).toBe('Clip 2.1%');

    const agxVal = container.querySelector('#hist-agx-val');
    expect(agxVal?.textContent).toBe('5.6%');
    expect(
      container.querySelector('#hist-badge-agx')?.classList.contains('hidden'),
    ).toBe(false);

    // Active state classes for clipping
    expect(
      container
        .querySelector('#hist-badge-shadow')
        ?.classList.contains('badge-active'),
    ).toBe(true);
    expect(
      container
        .querySelector('#hist-badge-sensor')
        ?.classList.contains('badge-active'),
    ).toBe(true);
  });

  it('triggers onToggleClippingOverlay when clicking the shadow or sensor badge', () => {
    const shadowBtn = container.querySelector(
      '#hist-badge-shadow',
    ) as HTMLButtonElement;
    shadowBtn.click();
    expect(onToggleClippingOverlay).toHaveBeenCalledTimes(1);

    const sensorBtn = container.querySelector(
      '#hist-badge-sensor',
    ) as HTMLButtonElement;
    sensorBtn.click();
    expect(onToggleClippingOverlay).toHaveBeenCalledTimes(2);
  });

  it('collapses and expands the graph and scale legend when toggling collapse', () => {
    expect(widget.getIsCollapsed()).toBe(false);

    const collapseBtn = container.querySelector(
      '#histogram-collapse-btn',
    ) as HTMLButtonElement;
    collapseBtn.click();

    expect(widget.getIsCollapsed()).toBe(true);
    expect(onToggleCollapse).toHaveBeenCalledWith(true);

    const graphContainer = container.querySelector(
      '#histogram-graph-container',
    );
    const scaleLegend = container.querySelector('#histogram-scale-legend');
    expect(graphContainer?.classList.contains('hidden')).toBe(true);
    expect(scaleLegend?.classList.contains('hidden')).toBe(true);

    // Toggle back
    collapseBtn.click();
    expect(widget.getIsCollapsed()).toBe(false);
    expect(onToggleCollapse).toHaveBeenCalledWith(false);
    expect(graphContainer?.classList.contains('hidden')).toBe(false);
    expect(scaleLegend?.classList.contains('hidden')).toBe(false);
  });

  it('updates Line 1 with Ansel Adams zone readout on canvas hover', () => {
    const canvas = container.querySelector(
      '.histogram-canvas',
    ) as HTMLCanvasElement;
    vi.spyOn(canvas, 'getBoundingClientRect').mockReturnValue({
      left: 0,
      top: 0,
      width: 240,
      height: 64,
      right: 240,
      bottom: 64,
      x: 0,
      y: 0,
      toJSON: () => {},
    });

    // Hover at 66.7% across the width (Zone V / 0.0 EV)
    const pointerMoveEvent = new PointerEvent('pointermove', {
      pointerType: 'mouse',
      clientX: 160,
      clientY: 32,
      bubbles: true,
    });
    canvas.dispatchEvent(pointerMoveEvent);

    const titleEl = container.querySelector('#histogram-title-readout');
    expect(titleEl?.textContent).toContain('Zone V');
    expect(titleEl?.textContent).toContain('18% Middle Grey');

    // Pointer leave restores idle title
    const pointerLeaveEvent = new PointerEvent('pointerleave', {
      pointerType: 'mouse',
    });
    canvas.dispatchEvent(pointerLeaveEvent);
    expect(titleEl?.textContent?.trim()).toBe('HISTOGRAM (EV)');
  });

  it('supports touch scrubbing via pointerdown, pointermove, pointerup, and pointercancel', () => {
    const canvas = container.querySelector(
      '.histogram-canvas',
    ) as HTMLCanvasElement;
    vi.spyOn(canvas, 'getBoundingClientRect').mockReturnValue({
      left: 0,
      top: 0,
      width: 240,
      height: 64,
      right: 240,
      bottom: 64,
      x: 0,
      y: 0,
      toJSON: () => {},
    });

    const captureSpy = vi.fn();
    const releaseSpy = vi.fn();
    canvas.setPointerCapture = captureSpy;
    canvas.releasePointerCapture = releaseSpy;

    const titleEl = container.querySelector('#histogram-title-readout');

    // Touch scrub near 66.7% -> Zone V
    canvas.dispatchEvent(
      new PointerEvent('pointerdown', {
        pointerId: 9,
        pointerType: 'touch',
        clientX: 160,
        clientY: 32,
        button: 0,
        bubbles: true,
        cancelable: true,
      }),
    );
    expect(captureSpy).toHaveBeenCalledWith(9);
    expect(titleEl?.textContent).toContain('Zone V');

    // Release clears touch readout
    canvas.dispatchEvent(
      new PointerEvent('pointerup', {
        pointerId: 9,
        pointerType: 'touch',
        bubbles: true,
      }),
    );
    expect(releaseSpy).toHaveBeenCalledWith(9);
    expect(titleEl?.textContent?.trim()).toBe('HISTOGRAM (EV)');

    // Second touch scrub terminated by pointercancel also clears cleanly
    canvas.dispatchEvent(
      new PointerEvent('pointerdown', {
        pointerId: 10,
        pointerType: 'touch',
        clientX: 160,
        clientY: 32,
        button: 0,
        bubbles: true,
        cancelable: true,
      }),
    );
    expect(titleEl?.textContent).toContain('Zone V');
    canvas.dispatchEvent(
      new PointerEvent('pointercancel', {
        pointerId: 10,
        pointerType: 'touch',
        bubbles: true,
      }),
    );
    expect(titleEl?.textContent?.trim()).toBe('HISTOGRAM (EV)');
  });

  it('starts collapsed when initialCollapsed is true without firing onToggleCollapse', () => {
    const mobileContainer = document.createElement('div');
    document.body.appendChild(mobileContainer);
    const mobileToggleSpy = vi.fn();

    const mobileWidget = new HistogramWidget(mobileContainer, {
      initialCollapsed: true,
      onToggleCollapse: mobileToggleSpy,
    });

    expect(mobileWidget.getIsCollapsed()).toBe(true);
    expect(mobileContainer.classList.contains('collapsed')).toBe(true);
    expect(
      mobileContainer
        .querySelector('#histogram-graph-container')
        ?.classList.contains('hidden'),
    ).toBe(true);
    expect(
      mobileContainer
        .querySelector('#histogram-scale-legend')
        ?.classList.contains('hidden'),
    ).toBe(true);
    expect(
      mobileContainer
        .querySelector('#histogram-collapse-btn')
        ?.getAttribute('aria-expanded'),
    ).toBe('false');
    expect(mobileToggleSpy).not.toHaveBeenCalled();
  });

  it('toggles collapse cleanly when clicking the header strip or collapse button', () => {
    const headerLine1 = container.querySelector(
      '.histogram-header-line1',
    ) as HTMLElement;
    const titleReadout = container.querySelector(
      '#histogram-title-readout',
    ) as HTMLElement;
    const collapseBtn = container.querySelector(
      '#histogram-collapse-btn',
    ) as HTMLButtonElement;

    expect(collapseBtn.getAttribute('aria-expanded')).toBe('true');

    // Clicking anywhere on the 1-line strip expands/collapses once
    titleReadout.click();
    expect(widget.getIsCollapsed()).toBe(true);
    expect(container.classList.contains('collapsed')).toBe(true);
    expect(collapseBtn.getAttribute('aria-expanded')).toBe('false');
    expect(onToggleCollapse).toHaveBeenCalledTimes(1);
    expect(onToggleCollapse).toHaveBeenLastCalledWith(true);

    // Clicking the button inside the strip must not double-toggle
    collapseBtn.click();
    expect(widget.getIsCollapsed()).toBe(false);
    expect(container.classList.contains('collapsed')).toBe(false);
    expect(collapseBtn.getAttribute('aria-expanded')).toBe('true');
    expect(onToggleCollapse).toHaveBeenCalledTimes(2);
    expect(onToggleCollapse).toHaveBeenLastCalledWith(false);

    // Clicking headerLine1 directly also toggles cleanly
    headerLine1.click();
    expect(widget.getIsCollapsed()).toBe(true);
    expect(onToggleCollapse).toHaveBeenCalledTimes(3);
  });
});
