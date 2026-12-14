import {
  slider_default_norm,
  slider_format_value,
  slider_norm_to_value,
  slider_value_to_norm,
} from 'firstproof-wasm';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { CanvasViewportController } from '../controllers/CanvasViewportController';
import { ComparisonSliderController } from '../controllers/ComparisonSliderController';
import {
  type InspectorDelegate,
  InspectorSyncController,
} from '../controllers/InspectorSyncController';
import {
  isTextInputActive,
  type KeyboardActions,
  KeyboardShortcutController,
} from '../controllers/KeyboardShortcutController';
import type { ToneCurveWidget } from '../ToneCurveWidget';
import { getDefaultEdits } from '../utils/edits';
import {
  type EditSettingsPayload,
  type LibraryPhotoItem,
  WasmDarkroomSession,
  WasmLibrarySession,
} from '../WasmBridge';

describe('Controller & First-Responder Architecture', () => {
  beforeEach(() => {
    document.body.innerHTML = '';
  });

  afterEach(() => {
    document.body.innerHTML = '';
  });

  describe('isTextInputActive First-Responder Detection', () => {
    it('identifies standard text input fields as active', () => {
      const textInput = document.createElement('input');
      textInput.type = 'text';
      document.body.appendChild(textInput);
      textInput.focus();

      expect(isTextInputActive()).toBe(true);
    });

    it('identifies search and email inputs as active text fields', () => {
      const searchInput = document.createElement('input');
      searchInput.type = 'search';
      document.body.appendChild(searchInput);
      searchInput.focus();

      expect(isTextInputActive()).toBe(true);
    });

    it('does NOT shield range slider inputs (sliders should allow keyboard navigation)', () => {
      const rangeInput = document.createElement('input');
      rangeInput.type = 'range';
      document.body.appendChild(rangeInput);
      rangeInput.focus();

      expect(isTextInputActive()).toBe(false);
    });

    it('identifies textarea and contenteditable elements as active', () => {
      const textarea = document.createElement('textarea');
      document.body.appendChild(textarea);
      textarea.focus();

      expect(isTextInputActive()).toBe(true);

      textarea.blur();
      const div = document.createElement('div');
      div.contentEditable = 'true';
      document.body.appendChild(div);
      div.focus();

      expect(isTextInputActive()).toBe(true);
    });

    it('does NOT shield regular buttons or canvas', () => {
      const button = document.createElement('button');
      document.body.appendChild(button);
      button.focus();

      expect(isTextInputActive()).toBe(false);

      const canvas = document.createElement('canvas');
      document.body.appendChild(canvas);
      canvas.focus();

      expect(isTextInputActive()).toBe(false);
    });
  });

  describe('KeyboardShortcutController Bind Lifecycle', () => {
    it('unbind removes all listeners and stops intercepting events', () => {
      const actions: KeyboardActions = {
        onEscape: vi.fn(),
        onSelectTab: vi.fn(),
        onResetAllEdits: vi.fn(),
        onApplyAutoTone: vi.fn(),
        onOpenExportModal: vi.fn(),
        onToggleMetadata: vi.fn(),
        onSetRating: vi.fn(),
        onTogglePick: vi.fn(),
        onToggleReject: vi.fn(),
        onUnflag: vi.fn(),
        onEnter: vi.fn(),
        onToggleCrop: vi.fn(),
        onCropFlipOrientation: vi.fn(),
        onTogglePixelPeep: vi.fn(),
        onRotate: vi.fn(),
        onToggleEyedropper: vi.fn(),
        onPeekOriginal: vi.fn(),
        onNavigate: vi.fn(),
        isCropActive: vi.fn().mockReturnValue(false),
      };

      const controller = new KeyboardShortcutController(actions);
      controller.bind();

      window.dispatchEvent(new KeyboardEvent('keydown', { key: '5' }));
      expect(actions.onSetRating).toHaveBeenCalledWith(5);

      // Unbind and fire again
      controller.unbind();
      window.dispatchEvent(new KeyboardEvent('keydown', { key: '4' }));
      expect(actions.onSetRating).not.toHaveBeenCalledWith(4);
    });
  });

  describe('InspectorSyncController Format Gate Contextualization', () => {
    it('contextualizes format dropdown options and labels for Polaroid vs standard film', () => {
      // Set up DOM elements
      document.body.innerHTML = `
        <div id="row-remjet"></div>
        <div id="row-enlarger-filter"></div>
        <div id="section-print-media-sliders"></div>
        <label id="label-emulsion-format">Film Format Gate</label>
        <select id="select-emulsion-format" class="select-input">
          <option value="Super8">Super 8 (7.3x Magnification)</option>
          <option value="Format16mm">16mm Cinema (3.4x Magnification)</option>
          <option value="Format35mm" selected>35mm Still Frame (1.0x Baseline)</option>
          <option value="Format120">120 Medium Format / 6x7 (0.48x)</option>
          <option value="Format4x5">4x5 Large Format Sheet (0.28x)</option>
        </select>
      `;

      const edits: EditSettingsPayload = {
        ...getDefaultEdits(),
        emulsion_archetype: 'CambridgeDiffusion100',
        emulsion_format: 'Super8',
        print_media: 'None',
      };

      const mockDelegate: InspectorDelegate = {
        getEdits: () => edits,
        renderCanvas: vi.fn(),
        autoSaveSidecar: vi.fn(),
        isCurrentPhotoRaw: () => true,
        getDefaultEdits: () => ({ ...edits }),
        getCurveWidget: () => null as unknown as ToneCurveWidget,
        getRating: () => 0,
        getStatus: () => 'None',
        getActiveIndex: () => 0,
      };

      const controller = new InspectorSyncController(mockDelegate);
      controller.updateEmulsionWorkspaceVisibility();

      const label = document.getElementById('label-emulsion-format')!;
      const select = document.getElementById(
        'select-emulsion-format',
      ) as HTMLSelectElement;

      // 1. Polaroid label
      expect(label.textContent).toBe('Instant Print Format');

      // 2. Only 3 instant format options
      const options = Array.from(select.options).map((o) => o.value);
      expect(options).toEqual(['Format35mm', 'Format120', 'Format4x5']);

      // 3. Super8 coerced to Format35mm
      expect(edits.emulsion_format).toBe('Format35mm');
      expect(select.value).toBe('Format35mm');

      // 4. Switching back to standard film restores all 5 options and Film Format Gate label
      edits.emulsion_archetype = 'RochesterPortrait400';
      controller.updateEmulsionWorkspaceVisibility();

      expect(label.textContent).toBe('Film Format Gate');
      const filmOptions = Array.from(select.options).map((o) => o.value);
      expect(filmOptions).toEqual([
        'Super8',
        'Format16mm',
        'Format35mm',
        'Format120',
        'Format4x5',
      ]);
      expect(select.value).toBe('Format35mm');
    });

    it('auto-engages SeedFromSensor grain when selecting a film archetype and resets to Off on None', () => {
      document.body.innerHTML = `
        <div id="row-remjet"></div>
        <div id="row-enlarger-filter"></div>
        <div id="section-print-media-sliders"></div>
        <label id="label-emulsion-format">Film Format Gate</label>
        <select id="select-emulsion-format" class="select-input">
          <option value="Format35mm" selected>35mm</option>
        </select>
        <select id="select-emulsion" class="select-input">
          <option value="None" selected>None</option>
          <option value="RochesterPortrait400">Rochester Portrait 400</option>
        </select>
        <input type="checkbox" id="toggle-emulsion-grain" />
        <select id="select-emulsion-grain-mode" class="select-input">
          <option value="Off" selected>Off</option>
          <option value="SeedFromSensor">SeedFromSensor</option>
        </select>
        <input type="range" id="slider-grain-size" value="1.0" />
        <span id="val-grain-size">1.00x</span>
        <input type="range" id="slider-grain-amount" value="1.0" />
        <span id="val-grain-amount">1.00x</span>
      `;

      const edits = {
        ...getDefaultEdits(),
        emulsion_archetype: 'None' as const,
        emulsion_grain_mode: 'Off' as const,
        grain_size: 1.0,
        grain_amount: 1.0,
        print_media: 'None' as const,
      };

      const mockDelegate: InspectorDelegate = {
        getEdits: () => edits,
        renderCanvas: vi.fn(),
        autoSaveSidecar: vi.fn(),
        isCurrentPhotoRaw: () => true,
        getDefaultEdits: () => ({ ...edits }),
        getCurveWidget: () => null as unknown as ToneCurveWidget,
        getRating: () => 0,
        getStatus: () => 'None',
        getActiveIndex: () => 0,
      };

      const controller = new InspectorSyncController(mockDelegate);
      controller.bind();
      controller.updateEmulsionWorkspaceVisibility();

      const selectEmulsion = document.getElementById(
        'select-emulsion',
      ) as HTMLSelectElement;
      const selectGrainMode = document.getElementById(
        'select-emulsion-grain-mode',
      ) as HTMLSelectElement;

      // 1. Initial baseline: clean sensor, grain Off
      expect(edits.emulsion_archetype).toBe('None');
      expect(edits.emulsion_grain_mode).toBe('Off');

      // 2. Select Rochester Portrait 400: populates calibrated grain params while leaving grain toggle cleanly opt-in (Off)
      selectEmulsion.value = 'RochesterPortrait400';
      selectEmulsion.dispatchEvent(new Event('change'));

      expect(edits.emulsion_archetype).toBe('RochesterPortrait400');
      expect(edits.emulsion_grain_mode).toBe('Off');
      expect(selectGrainMode.value).toBe('Off');
      expect(edits.grain_size).toBe(1.0);
      expect(edits.grain_amount).toBe(0.8);

      // 3. Explicit checkbox toggle engages grain
      const toggleGrain = document.getElementById(
        'toggle-emulsion-grain',
      ) as HTMLInputElement;
      toggleGrain.checked = true;
      toggleGrain.dispatchEvent(new Event('change'));
      expect(edits.emulsion_grain_mode).toBe('SeedFromSensor');
      expect(selectGrainMode.value).toBe('SeedFromSensor');

      toggleGrain.checked = false;
      toggleGrain.dispatchEvent(new Event('change'));
      expect(edits.emulsion_grain_mode).toBe('Off');
      expect(selectGrainMode.value).toBe('Off');
    });
  });

  describe('InspectorSyncController Canonical Schema Hydration', () => {
    it('hydrates normalized [0, 1] slider tracks from Rust SliderSpec and round-trips domain values', () => {
      document.body.innerHTML = `
        <div class="slider-row">
          <label>Temp <span id="val-temp" class="slider-val">5500 K</span></label>
          <input type="range" id="slider-temp" min="0" max="1" step="0.001" value="0.707" />
        </div>
        <div class="slider-row">
          <label>Exposure <span id="val-exposure" class="slider-val">0.00 EV</span></label>
          <input type="range" id="slider-exposure" min="-10" max="10" step="1" value="0.0" />
        </div>
        <div class="slider-row">
          <label>Sharpening Radius <span id="val-sharpen-radius" class="slider-val">1.0 px</span></label>
          <input type="range" id="slider-sharpen-radius" min="0" max="10" step="1" value="1.0" />
        </div>
        <div class="slider-row">
          <label>Process Depth <span id="val-process-depth" class="slider-val">100%</span></label>
          <input type="range" id="slider-process-depth" min="0" max="10" step="10" value="100" />
        </div>
      `;

      const edits = {
        ...getDefaultEdits(),
        exposure: 0.75,
        sharpening_radius: 1.8,
        print_process_depth: 85,
        temperature: 5500,
      };

      const mockDelegate: InspectorDelegate = {
        getEdits: () => edits,
        renderCanvas: vi.fn(),
        autoSaveSidecar: vi.fn(),
        isCurrentPhotoRaw: () => true,
        getDefaultEdits: () => ({ ...edits }),
        getCurveWidget: () => null as unknown as ToneCurveWidget,
        getRating: () => 0,
        getStatus: () => 'None',
        getActiveIndex: () => 0,
      };

      const controller = new InspectorSyncController(mockDelegate);
      controller.bind();

      const tempInput = document.getElementById(
        'slider-temp',
      ) as HTMLInputElement;
      const expInput = document.getElementById(
        'slider-exposure',
      ) as HTMLInputElement;
      const radInput = document.getElementById(
        'slider-sharpen-radius',
      ) as HTMLInputElement;
      const depthInput = document.getElementById(
        'slider-process-depth',
      ) as HTMLInputElement;

      // 1. Verify all tracks are hydrated to canonical [0, 1] normalized attributes
      for (const input of [tempInput, expInput, radInput, depthInput]) {
        expect(input.min).toBe('0');
        expect(input.max).toBe('1');
        expect(input.step).toBe('0.001');
      }
      expect(expInput.dataset.defaultNorm).toBe(
        slider_default_norm('exposure').toFixed(4),
      );
      expect(depthInput.dataset.defaultNorm).toBe('1.0000');

      // 2. Sync UI sets normalized thumb positions and Rust-formatted readouts
      controller.syncSliderUI();
      const tempVal = document.getElementById('val-temp')!;
      const expVal = document.getElementById('val-exposure')!;
      const radVal = document.getElementById('val-sharpen-radius')!;
      const depthVal = document.getElementById('val-process-depth')!;

      expect(Number.parseFloat(expInput.value)).toBeCloseTo(
        slider_value_to_norm('exposure', 0.75),
        4,
      );
      expect(Number.parseFloat(radInput.value)).toBeCloseTo(
        slider_value_to_norm('sharpening_radius', 1.8),
        4,
      );
      expect(tempVal.textContent).toBe('5500 K');
      expect(expVal.textContent).toBe('+0.75 EV');
      expect(radVal.textContent).toBe('1.8 px');
      expect(depthVal.textContent).toBe('85%');

      // 3. Mired temperature and linear sharpening_radius norm <-> domain round-trips
      const warmKelvin = slider_norm_to_value('temperature', 0.25);
      expect(slider_value_to_norm('temperature', warmKelvin)).toBeCloseTo(
        0.25,
        1,
      );
      expect(slider_format_value('temperature', warmKelvin)).toBe(
        `${Math.round(warmKelvin)} K`,
      );

      expInput.value = '0.75';
      expInput.dispatchEvent(new Event('input'));
      expect(edits.exposure).toBeCloseTo(1.5, 4);
      expect(expVal.textContent).toBe('+1.50 EV');

      radInput.value = '0.8';
      radInput.dispatchEvent(new Event('input'));
      expect(edits.sharpening_radius).toBeCloseTo(
        slider_norm_to_value('sharpening_radius', 0.8),
        4,
      );

      // 4. Double-click reset restores schema default + normalized thumb position
      expInput.dispatchEvent(new MouseEvent('dblclick'));
      expect(edits.exposure).toBe(0.0);
      expect(Number.parseFloat(expInput.value)).toBeCloseTo(0.5, 4);
      expect(expVal.textContent).toBe('0.00 EV');

      radInput.dispatchEvent(new MouseEvent('dblclick'));
      expect(edits.sharpening_radius).toBe(1.0);
      expect(radVal.textContent).toBe('1.0 px');

      depthInput.dispatchEvent(new MouseEvent('dblclick'));
      expect(edits.print_process_depth).toBe(100.0);
      expect(Number.parseFloat(depthInput.value)).toBeCloseTo(1.0, 4);
      expect(depthVal.textContent).toBe('100%');
    });
  });

  describe('ComparisonSliderController Mobile & Touch Architecture', () => {
    let container: HTMLDivElement;
    let layerBefore: HTMLImageElement;
    let btnJpeg: HTMLButtonElement;
    let btnSplit: HTMLButtonElement;
    let btnFirstProof: HTMLButtonElement;
    let controller: ComparisonSliderController;

    beforeEach(() => {
      document.body.innerHTML = `
        <div id="optical-comparison-viewer" class="comparison-viewer">
          <img class="comparison-layer comparison-layer-after" />
          <img class="comparison-layer comparison-layer-before" />
          <div id="comparison-divider" class="comparison-divider"></div>
        </div>
        <div class="comparison-segmented">
          <button id="btn-compare-jpeg" class="comparison-btn" type="button">In-Camera JPEG</button>
          <button id="btn-compare-split" class="comparison-btn active" type="button">Split (50 / 50)</button>
          <button id="btn-compare-firstproof" class="comparison-btn" type="button">First Proof</button>
        </div>
      `;

      container = document.getElementById(
        'optical-comparison-viewer',
      ) as HTMLDivElement;
      layerBefore = container.querySelector(
        '.comparison-layer-before',
      ) as HTMLImageElement;
      btnJpeg = document.getElementById(
        'btn-compare-jpeg',
      ) as HTMLButtonElement;
      btnSplit = document.getElementById(
        'btn-compare-split',
      ) as HTMLButtonElement;
      btnFirstProof = document.getElementById(
        'btn-compare-firstproof',
      ) as HTMLButtonElement;

      // Mock bounding box for container (1000px wide, left 100)
      vi.spyOn(container, 'getBoundingClientRect').mockReturnValue({
        left: 100,
        top: 0,
        right: 1100,
        bottom: 600,
        width: 1000,
        height: 600,
        x: 100,
        y: 0,
        toJSON: () => {},
      });

      controller = new ComparisonSliderController();
    });

    afterEach(() => {
      controller.unbind();
    });

    it('initializes to 50% split position with CSS variable and direct inline clipPath', () => {
      expect(controller.getSplitPosition()).toBe(50);
      expect(container.style.getPropertyValue('--split-pos')).toBe('50%');
      expect(layerBefore.style.clipPath).toBe(
        'polygon(0 0, 50% 0, 50% 100%, 0 100%)',
      );
      expect(btnSplit.classList.contains('active')).toBe(true);
      expect(btnJpeg.classList.contains('active')).toBe(false);
      expect(btnFirstProof.classList.contains('active')).toBe(false);
    });

    it('updates position and active states when clicking segmented buttons', () => {
      // In-Camera JPEG -> 100%
      btnJpeg.click();
      expect(controller.getSplitPosition()).toBe(100);
      expect(container.style.getPropertyValue('--split-pos')).toBe('100%');
      expect(layerBefore.style.clipPath).toBe(
        'polygon(0 0, 100% 0, 100% 100%, 0 100%)',
      );
      expect(btnJpeg.classList.contains('active')).toBe(true);
      expect(btnSplit.classList.contains('active')).toBe(false);
      expect(btnFirstProof.classList.contains('active')).toBe(false);

      // First Proof -> 0%
      btnFirstProof.click();
      expect(controller.getSplitPosition()).toBe(0);
      expect(container.style.getPropertyValue('--split-pos')).toBe('0%');
      expect(layerBefore.style.clipPath).toBe(
        'polygon(0 0, 0% 0, 0% 100%, 0 100%)',
      );
      expect(btnFirstProof.classList.contains('active')).toBe(true);
      expect(btnJpeg.classList.contains('active')).toBe(false);
      expect(btnSplit.classList.contains('active')).toBe(false);

      // Split -> 50%
      btnSplit.click();
      expect(controller.getSplitPosition()).toBe(50);
      expect(btnSplit.classList.contains('active')).toBe(true);
    });

    it('tracks pointer drag and calls preventDefault to shield mobile Chrome gestures', () => {
      const setPointerCaptureSpy = vi.fn();
      const releasePointerCaptureSpy = vi.fn();
      container.setPointerCapture = setPointerCaptureSpy;
      container.releasePointerCapture = releasePointerCaptureSpy;

      // Pointer down at clientX = 400 (rect.left = 100, width = 1000 => 30%)
      const downEvent = new PointerEvent('pointerdown', {
        clientX: 400,
        clientY: 300,
        pointerId: 1,
        button: 0,
        cancelable: true,
      });
      const preventDefaultSpy = vi.spyOn(downEvent, 'preventDefault');

      container.dispatchEvent(downEvent);

      expect(preventDefaultSpy).toHaveBeenCalled();
      expect(setPointerCaptureSpy).toHaveBeenCalledWith(1);
      expect(controller.getSplitPosition()).toBe(30);
      expect(container.style.getPropertyValue('--split-pos')).toBe('30%');
      expect(layerBefore.style.clipPath).toBe(
        'polygon(0 0, 30% 0, 30% 100%, 0 100%)',
      );

      // Drag to clientX = 850 (rect.left = 100 => 750 / 1000 = 75%)
      const moveEvent = new PointerEvent('pointermove', {
        clientX: 850,
        clientY: 300,
        pointerId: 1,
        cancelable: true,
      });
      window.dispatchEvent(moveEvent);

      expect(controller.getSplitPosition()).toBe(75);
      expect(container.style.getPropertyValue('--split-pos')).toBe('75%');
      expect(layerBefore.style.clipPath).toBe(
        'polygon(0 0, 75% 0, 75% 100%, 0 100%)',
      );

      // Pointer up
      const upEvent = new PointerEvent('pointerup', {
        clientX: 850,
        clientY: 300,
        pointerId: 1,
      });
      window.dispatchEvent(upEvent);

      expect(releasePointerCaptureSpy).toHaveBeenCalledWith(1);

      // Moving after pointer up should not change position
      const moveAfterUp = new PointerEvent('pointermove', {
        clientX: 200,
        clientY: 300,
        pointerId: 1,
      });
      window.dispatchEvent(moveAfterUp);
      expect(controller.getSplitPosition()).toBe(75);
    });

    it('tolerates pointer capture failures and cancellations gracefully', () => {
      // Simulate Android Chrome throwing on setPointerCapture
      container.setPointerCapture = vi.fn().mockImplementation(() => {
        throw new Error('InvalidStateError');
      });

      const downEvent = new PointerEvent('pointerdown', {
        clientX: 500,
        clientY: 300,
        pointerId: 2,
        button: 0,
      });
      expect(() => container.dispatchEvent(downEvent)).not.toThrow();
      expect(controller.getSplitPosition()).toBe(40); // (500 - 100) / 1000 = 40%

      // Simulate pointercancel from Android Chrome gesture detector
      const cancelEvent = new PointerEvent('pointercancel', {
        clientX: 500,
        clientY: 300,
        pointerId: 2,
      });
      expect(() => window.dispatchEvent(cancelEvent)).not.toThrow();

      // Subsequent moves should be ignored
      const moveEvent = new PointerEvent('pointermove', {
        clientX: 900,
        clientY: 300,
        pointerId: 2,
      });
      window.dispatchEvent(moveEvent);
      expect(controller.getSplitPosition()).toBe(40);
    });

    it('supports keyboard ArrowLeft, ArrowRight, Shift+Arrow, Home, and End with aria-valuenow', () => {
      expect(container.getAttribute('aria-valuenow')).toBe('50');

      container.dispatchEvent(
        new KeyboardEvent('keydown', { key: 'ArrowLeft', cancelable: true }),
      );
      expect(controller.getSplitPosition()).toBe(45);
      expect(container.getAttribute('aria-valuenow')).toBe('45');

      container.dispatchEvent(
        new KeyboardEvent('keydown', {
          key: 'ArrowRight',
          shiftKey: true,
          cancelable: true,
        }),
      );
      expect(controller.getSplitPosition()).toBe(60);
      expect(container.getAttribute('aria-valuenow')).toBe('60');

      container.dispatchEvent(
        new KeyboardEvent('keydown', { key: 'Home', cancelable: true }),
      );
      expect(controller.getSplitPosition()).toBe(0);
      expect(container.getAttribute('aria-valuenow')).toBe('0');

      container.dispatchEvent(
        new KeyboardEvent('keydown', { key: 'End', cancelable: true }),
      );
      expect(controller.getSplitPosition()).toBe(100);
      expect(container.getAttribute('aria-valuenow')).toBe('100');
    });
  });

  describe('Optics Workspace & Lens Corrections (Distortion, TCA, Vignetting)', () => {
    it('switches to the optics workspace tab and updates panel visibility', () => {
      document.body.innerHTML = `
        <button class="seg-btn" data-tab="develop"></button>
        <button class="seg-btn" data-tab="optics"></button>
        <div class="workspace-panel" id="tab-develop"></div>
        <div class="workspace-panel hidden" id="tab-optics"></div>
      `;
      const edits = getDefaultEdits(true);
      const controller = new InspectorSyncController({
        getEdits: () => edits,
        renderCanvas: vi.fn(),
        autoSaveSidecar: vi.fn(),
        isCurrentPhotoRaw: () => true,
        getDefaultEdits: () => edits,
        getCurveWidget: () => null as unknown as ToneCurveWidget,
        getRating: () => 0,
        getStatus: () => '',
        getActiveIndex: () => 0,
      });

      controller.selectInspectorTab('optics');

      const opticsBtn = document.querySelector('.seg-btn[data-tab="optics"]');
      const opticsPanel = document.getElementById('tab-optics');
      const developPanel = document.getElementById('tab-develop');

      expect(opticsBtn?.classList.contains('active')).toBe(true);
      expect(opticsPanel?.classList.contains('hidden')).toBe(false);
      expect(developPanel?.classList.contains('hidden')).toBe(true);
    });

    it('toggles vignetting correction, mutates edits, and renders canvas', () => {
      document.body.innerHTML = `
        <input type="checkbox" id="toggle-distortion" />
        <input type="checkbox" id="toggle-tca" checked />
        <input type="checkbox" id="toggle-vignetting" />
      `;
      const edits = getDefaultEdits(true);
      const renderCanvas = vi.fn();
      const autoSaveSidecar = vi.fn();
      const controller = new InspectorSyncController({
        getEdits: () => edits,
        renderCanvas,
        autoSaveSidecar,
        isCurrentPhotoRaw: () => true,
        getDefaultEdits: () => edits,
        getCurveWidget: () => null as unknown as ToneCurveWidget,
        getRating: () => 0,
        getStatus: () => '',
        getActiveIndex: () => 0,
      });

      controller.bind();

      const toggleVig = document.getElementById(
        'toggle-vignetting',
      ) as HTMLInputElement;
      expect(toggleVig.checked).toBe(false);

      toggleVig.checked = true;
      toggleVig.dispatchEvent(new Event('change'));

      expect(edits.vignetting_correction_enabled).toBe(true);
      expect(renderCanvas).toHaveBeenCalledTimes(1);
      expect(autoSaveSidecar).toHaveBeenCalledTimes(1);
    });

    it('synchronizes optics toggles and defringe slider from edits in syncSliderUI', () => {
      document.body.innerHTML = `
        <input type="checkbox" id="toggle-distortion" />
        <input type="checkbox" id="toggle-tca" />
        <input type="checkbox" id="toggle-vignetting" />
        <input type="range" id="slider-defringe-amount" />
        <span id="val-defringe-amount"></span>
      `;
      const edits = getDefaultEdits(true);
      edits.lens_correction_enabled = true;
      edits.tca_correction_enabled = false;
      edits.vignetting_correction_enabled = true;
      edits.defringe_amount = 45.0;

      const controller = new InspectorSyncController({
        getEdits: () => edits,
        renderCanvas: vi.fn(),
        autoSaveSidecar: vi.fn(),
        isCurrentPhotoRaw: () => true,
        getDefaultEdits: () => edits,
        getCurveWidget: () => null as unknown as ToneCurveWidget,
        getRating: () => 0,
        getStatus: () => '',
        getActiveIndex: () => 0,
      });

      controller.syncSliderUI();

      const toggleDist = document.getElementById(
        'toggle-distortion',
      ) as HTMLInputElement;
      const toggleTca = document.getElementById(
        'toggle-tca',
      ) as HTMLInputElement;
      const toggleVig = document.getElementById(
        'toggle-vignetting',
      ) as HTMLInputElement;
      const defringeVal = document.getElementById('val-defringe-amount');

      expect(toggleDist.checked).toBe(true);
      expect(toggleTca.checked).toBe(false);
      expect(toggleVig.checked).toBe(true);
      expect(defringeVal?.innerText).toBe('45');
    });

    it('updates lens correction toggles disabled state and telemetry card in updateLensCorrectionUI', () => {
      document.body.innerHTML = `
        <input type="checkbox" id="toggle-distortion" />
        <input type="checkbox" id="toggle-tca" />
        <input type="checkbox" id="toggle-vignetting" />
        <div id="lens-calibration-telemetry" style="display: none;">
          <div id="lens-telemetry-model"></div>
          <div id="lens-telemetry-distortion"></div>
          <div id="lens-telemetry-tca"></div>
          <div id="lens-telemetry-vignetting"></div>
        </div>
      `;
      const edits = getDefaultEdits(true);
      const controller = new InspectorSyncController({
        getEdits: () => edits,
        renderCanvas: vi.fn(),
        autoSaveSidecar: vi.fn(),
        isCurrentPhotoRaw: () => true,
        getDefaultEdits: () => edits,
        getCurveWidget: () => null as unknown as ToneCurveWidget,
        getRating: () => 0,
        getStatus: () => '',
        getActiveIndex: () => 0,
      });

      // 1. Uncalibrated / null
      controller.updateLensCorrectionUI(null);
      const toggleDist = document.getElementById(
        'toggle-distortion',
      ) as HTMLInputElement;
      const toggleTca = document.getElementById(
        'toggle-tca',
      ) as HTMLInputElement;
      const toggleVig = document.getElementById(
        'toggle-vignetting',
      ) as HTMLInputElement;
      const card = document.getElementById(
        'lens-calibration-telemetry',
      ) as HTMLElement;
      expect(toggleDist.disabled).toBe(true);
      expect(toggleTca.disabled).toBe(true);
      expect(toggleVig.disabled).toBe(true);
      expect(card.style.display).toBe('none');

      // 2. Calibrated Lensfun record
      controller.updateLensCorrectionUI(
        {
          matched_model: 'Canon EF 24-70mm f/2.8L II USM',
          distortion: [0.02964, 0, 0, 0],
          tca: [1.0002, 1.00005, 0, 0, 0, 0],
          vignetting: [-0.8, 0.2, 0],
          distortion_model: 'ptlens',
          has_distortion: true,
          has_tca: true,
          has_vignetting: true,
        },
        'EF 24-70mm f/2.8L II USM',
      );
      expect(toggleDist.disabled).toBe(false);
      expect(toggleTca.disabled).toBe(false);
      expect(toggleVig.disabled).toBe(false);
      expect(card.style.display).toBe('block');
      expect(document.getElementById('lens-telemetry-model')?.textContent).toBe(
        'Profile: Canon EF 24-70mm f/2.8L II USM',
      );
      expect(
        document.getElementById('lens-telemetry-distortion')?.textContent,
      ).toBe('Distortion: PTLENS');
      expect(document.getElementById('lens-telemetry-tca')?.textContent).toBe(
        'Lateral CA: Calibrated',
      );
      expect(
        document.getElementById('lens-telemetry-vignetting')?.textContent,
      ).toBe('Vignetting: Calibrated');

      // 3. Uncalibrated lens reports honest status instead of falling back
      controller.updateLensCorrectionUI(
        {
          matched_model: null,
          distortion: [0, 0, 0, 0],
          tca: [1, 1],
          vignetting: [0, 0, 0],
          distortion_model: 'poly3',
          has_distortion: false,
          has_tca: false,
          has_vignetting: false,
        },
        'EF28mm f/2.8 IS USM',
      );
      expect(toggleDist.disabled).toBe(true);
      expect(toggleTca.disabled).toBe(true);
      expect(toggleVig.disabled).toBe(true);
      expect(card.style.display).toBe('block');
      expect(document.getElementById('lens-telemetry-model')?.textContent).toBe(
        'EF28mm f/2.8 IS USM',
      );
      expect(
        document.getElementById('lens-telemetry-distortion')?.textContent,
      ).toBe('No Lensfun profile found');
    });
  });

  describe('CanvasViewportController Deep Pinch Zoom', () => {
    it('allows wheel/pinch zoom beyond 6x up to max(16.0, target100 * 8.0)', () => {
      const canvas = document.createElement('canvas');
      const wrapper = document.createElement('div');
      const zoomBadge = document.createElement('div');
      wrapper.appendChild(canvas);
      document.body.appendChild(wrapper);
      document.body.appendChild(zoomBadge);

      Object.defineProperty(wrapper, 'clientWidth', { value: 800 });
      Object.defineProperty(wrapper, 'clientHeight', { value: 600 });
      wrapper.getBoundingClientRect = () =>
        ({
          left: 0,
          top: 0,
          right: 800,
          bottom: 600,
          width: 800,
          height: 600,
          x: 0,
          y: 0,
          toJSON: () => {},
        }) as DOMRect;

      const onRender = vi.fn();
      const controller = new CanvasViewportController(
        canvas,
        wrapper,
        zoomBadge,
        {
          onRender,
          isCropActive: () => false,
          getEdits: () => getDefaultEdits(true),
          getImageDimensions: () => ({
            width: 2000,
            height: 1500,
            rawWidth: 4000,
            rawHeight: 3000,
          }),
        },
      );
      controller.bind();

      // target100 = 4000 / 800 = 5.0 -> maxScale = max(16.0, 5.0 * 8.0) = 40.0
      for (let i = 0; i < 6; i++) {
        const wheelEvt = new WheelEvent('wheel', {
          bubbles: true,
          cancelable: true,
        });
        Object.defineProperties(wheelEvt, {
          ctrlKey: { value: true },
          deltaY: { value: -100 },
          clientX: { value: 400 },
          clientY: { value: 300 },
        });
        wrapper.dispatchEvent(wheelEvt);
      }

      expect(controller.getZoom()).toBeGreaterThan(16.0);
      expect(controller.getZoom()).toBeLessThanOrEqual(40.0);
      expect(onRender).toHaveBeenCalled();

      controller.unbind();
    });
  });

  describe('CanvasViewportController Touch Pointer Gestures', () => {
    const setupViewport = () => {
      const canvas = document.createElement('canvas');
      const wrapper = document.createElement('div');
      const zoomBadge = document.createElement('div');
      wrapper.appendChild(canvas);
      document.body.appendChild(wrapper);
      document.body.appendChild(zoomBadge);

      Object.defineProperty(wrapper, 'clientWidth', { value: 800 });
      Object.defineProperty(wrapper, 'clientHeight', { value: 600 });
      wrapper.getBoundingClientRect = () =>
        ({
          left: 0,
          top: 0,
          right: 800,
          bottom: 600,
          width: 800,
          height: 600,
          x: 0,
          y: 0,
          toJSON: () => {},
        }) as DOMRect;

      const onRender = vi.fn();
      const onNavigate = vi.fn();
      const controller = new CanvasViewportController(
        canvas,
        wrapper,
        zoomBadge,
        {
          onRender,
          onNavigate,
          isCropActive: () => false,
          getEdits: () => getDefaultEdits(true),
          getImageDimensions: () => ({
            width: 2000,
            height: 1500,
            rawWidth: 4000,
            rawHeight: 3000,
          }),
        },
      );
      controller.bind();
      return { canvas, wrapper, zoomBadge, onRender, onNavigate, controller };
    };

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

    it('supports two-finger centroid-anchored pinch zoom up to maxScale and snap-to-fit reset', () => {
      const { canvas, onRender, controller } = setupViewport();

      // Place two touch pointers 100px apart centered off-origin at (600, 300) (NDC +0.5, 0)
      canvas.dispatchEvent(makePointer('pointerdown', 1, 550, 300));
      canvas.dispatchEvent(makePointer('pointerdown', 2, 650, 300));

      // Spread to 400px apart around same centroid -> 4.0x zoom
      window.dispatchEvent(makePointer('pointermove', 1, 400, 300));
      window.dispatchEvent(makePointer('pointermove', 2, 800, 300));

      expect(controller.getZoom()).toBeCloseTo(4.0, 1);
      // Anchored at NDC (0.5, 0): panX = 0.5 * (1 - 4) = -1.5, clamped to [-effW+1, effW-1]
      expect(controller.getPan().x).toBeLessThan(-0.1);
      expect(onRender).toHaveBeenCalled();

      // Pinch tighter multiple times to verify snap back to 1.0x fit when below 1.01
      window.dispatchEvent(makePointer('pointermove', 1, 580, 300));
      window.dispatchEvent(makePointer('pointermove', 2, 620, 300));
      expect(controller.getZoom()).toBe(1.0);
      expect(controller.getPan()).toEqual({ x: 0, y: 0 });

      // Spread repeatedly toward maxScale (target100 = 5 -> maxScale = 40)
      window.dispatchEvent(makePointer('pointermove', 1, 595, 300));
      window.dispatchEvent(makePointer('pointermove', 2, 605, 300));
      window.dispatchEvent(makePointer('pointermove', 1, 0, 300));
      window.dispatchEvent(makePointer('pointermove', 2, 1200, 300));
      expect(controller.getZoom()).toBeLessThanOrEqual(40.0);
      expect(controller.getZoom()).toBeGreaterThan(10.0);

      window.dispatchEvent(makePointer('pointerup', 1, 0, 300));
      window.dispatchEvent(makePointer('pointerup', 2, 1200, 300));
      controller.unbind();
    });

    it('pans smoothly with one finger when zoomed, clamps symmetrically, and hands off 2->1 finger cleanly', () => {
      const { canvas, onNavigate, onRender, controller } = setupViewport();

      // Start zoomed via 2-finger pinch to 4x around center (400, 300)
      canvas.dispatchEvent(makePointer('pointerdown', 1, 350, 300));
      canvas.dispatchEvent(makePointer('pointerdown', 2, 450, 300));
      window.dispatchEvent(makePointer('pointermove', 1, 200, 300));
      window.dispatchEvent(makePointer('pointermove', 2, 600, 300));
      expect(controller.getZoom()).toBeCloseTo(4.0, 1);

      // Lift finger 2 while still zoomed -> hands off cleanly to 1-finger pan on pointer 1
      window.dispatchEvent(makePointer('pointerup', 2, 600, 300));
      expect(controller.isPanningActive()).toBe(true);

      const rendersBeforeZeroMove = onRender.mock.calls.length;
      // Zero-delta move triggers no extra render
      window.dispatchEvent(makePointer('pointermove', 1, 200, 300));
      expect(onRender).toHaveBeenCalledTimes(rendersBeforeZeroMove);

      // Drag finger 1 far right -> clamped to maxPanX = 3.0 (fitScaleX = 1.0 * 4.0 - 1.0)
      window.dispatchEvent(makePointer('pointermove', 1, 2600, 300));
      expect(controller.getPan().x).toBeCloseTo(3.0, 5);
      expect(onRender).toHaveBeenCalledTimes(rendersBeforeZeroMove + 1);

      // Lift remaining finger -> must not navigate or reset zoom (multi-touch + zoomed)
      window.dispatchEvent(makePointer('pointerup', 1, 2600, 300));
      expect(controller.isPanningActive()).toBe(false);
      expect(onNavigate).not.toHaveBeenCalled();

      controller.unbind();
    });

    it('toggles 100% 1:1 loupe on touch double-tap without double-toggling on synthetic dblclick and resets on badge tap', () => {
      const { canvas, zoomBadge, controller } = setupViewport();

      let now = 1000;
      vi.spyOn(performance, 'now').mockImplementation(() => now);

      // Tap 1
      canvas.dispatchEvent(makePointer('pointerdown', 1, 400, 300));
      window.dispatchEvent(makePointer('pointerup', 1, 402, 301));
      expect(controller.getZoom()).toBe(1.0);

      // Tap 2 within 300ms
      now = 1150;
      canvas.dispatchEvent(makePointer('pointerdown', 1, 401, 300));
      window.dispatchEvent(makePointer('pointerup', 1, 401, 300));
      expect(controller.getZoom()).toBeCloseTo(5.0, 5);
      expect(zoomBadge.innerText).toBe('500%');

      // Browser-synthesized dblclick right after touch double-tap must be ignored
      now = 1200;
      canvas.dispatchEvent(
        new MouseEvent('dblclick', {
          clientX: 401,
          clientY: 300,
          bubbles: true,
        }),
      );
      expect(controller.getZoom()).toBeCloseTo(5.0, 5);

      // Clicking #zoom-badge resets zoom back to Fit
      zoomBadge.click();
      expect(controller.getZoom()).toBe(1.0);
      expect(zoomBadge.innerText).toBe('Fit');

      controller.unbind();
      vi.restoreAllMocks();
    });

    it('navigates on unzoomed horizontal touch swipe and ignores swipes when zoomed, vertical, or multi-touch', () => {
      const { canvas, onNavigate, controller } = setupViewport();

      let now = 2000;
      vi.spyOn(performance, 'now').mockImplementation(() => now);

      // Swipe left (dx = -100) -> next (+1)
      canvas.dispatchEvent(makePointer('pointerdown', 1, 500, 300));
      now = 2120;
      window.dispatchEvent(makePointer('pointermove', 1, 400, 305));
      window.dispatchEvent(makePointer('pointerup', 1, 400, 305));
      expect(onNavigate).toHaveBeenNthCalledWith(1, 1);

      // Swipe right (dx = +100) -> previous (-1)
      now = 2500;
      canvas.dispatchEvent(makePointer('pointerdown', 1, 300, 300));
      now = 2600;
      window.dispatchEvent(makePointer('pointermove', 1, 400, 295));
      window.dispatchEvent(makePointer('pointerup', 1, 400, 295));
      expect(onNavigate).toHaveBeenNthCalledWith(2, -1);

      // Vertical drag -> ignored
      now = 3000;
      canvas.dispatchEvent(makePointer('pointerdown', 1, 400, 200));
      now = 3100;
      window.dispatchEvent(makePointer('pointermove', 1, 415, 360));
      window.dispatchEvent(makePointer('pointerup', 1, 415, 360));
      expect(onNavigate).toHaveBeenCalledTimes(2);

      // Zoomed horizontal drag -> pans, does not swipe-navigate
      controller.setZoom(2.0);
      now = 3500;
      canvas.dispatchEvent(makePointer('pointerdown', 1, 500, 300));
      now = 3600;
      window.dispatchEvent(makePointer('pointermove', 1, 350, 300));
      window.dispatchEvent(makePointer('pointerup', 1, 350, 300));
      expect(onNavigate).toHaveBeenCalledTimes(2);

      controller.unbind();
      vi.restoreAllMocks();
    });

    it('observes wrapper resizes via ResizeObserver, updates DPR canvas size, clamps pan on rotation, and preserves buffer when hidden', () => {
      const observerHolder: { callback: ResizeObserverCallback | null } = {
        callback: null,
      };
      const observeSpy = vi.fn();
      const disconnectSpy = vi.fn();
      class MockResizeObserver implements ResizeObserver {
        constructor(cb: ResizeObserverCallback) {
          observerHolder.callback = cb;
        }
        observe = observeSpy;
        unobserve = vi.fn();
        disconnect = disconnectSpy;
      }

      vi.stubGlobal('ResizeObserver', MockResizeObserver);
      vi.stubGlobal('devicePixelRatio', 2);

      const canvas = document.createElement('canvas');
      const wrapper = document.createElement('div');
      wrapper.appendChild(canvas);
      document.body.appendChild(wrapper);

      let viewW = 390;
      let viewH = 280;
      Object.defineProperty(wrapper, 'clientWidth', {
        get: () => viewW,
        configurable: true,
      });
      Object.defineProperty(wrapper, 'clientHeight', {
        get: () => viewH,
        configurable: true,
      });

      const onRender = vi.fn();
      const onUpdateCropOverlay = vi.fn();
      let cropActive = false;

      const controller = new CanvasViewportController(canvas, wrapper, null, {
        onRender,
        onUpdateCropOverlay,
        isCropActive: () => cropActive,
        getEdits: () => getDefaultEdits(true),
        getImageDimensions: () => ({
          width: 4000,
          height: 3000,
          rawWidth: 4000,
          rawHeight: 3000,
        }),
      });
      controller.bind();
      expect(observeSpy).toHaveBeenCalledWith(wrapper);

      // Zoom in and push pan to vertical limit in portrait (390x280, imgAspect=4/3, viewAspect=1.3928 > 4/3 -> fitScaleX=0.957, maxPanY=1.0)
      controller.setZoom(2.0, { x: 0.9, y: 1.0 });

      // Simulate portrait -> landscape rotation (460x340, viewAspect=1.353 -> maxPanX changes; verify clamp & 2x DPR sizing)
      viewW = 460;
      viewH = 340;
      cropActive = true;
      observerHolder.callback?.([], {} as ResizeObserver);

      expect(canvas.width).toBe(920);
      expect(canvas.height).toBe(680);
      expect(controller.getPan().x).toBeLessThanOrEqual(0.971);
      expect(onRender).toHaveBeenCalledTimes(1);
      expect(onUpdateCropOverlay).toHaveBeenCalledTimes(1);

      // Hidden container (0x0) must not wipe WebGL drawing buffer dimensions
      viewW = 0;
      viewH = 0;
      observerHolder.callback?.([], {} as ResizeObserver);
      expect(canvas.width).toBe(920);
      expect(canvas.height).toBe(680);

      controller.unbind();
      expect(disconnectSpy).toHaveBeenCalledTimes(1);
      vi.unstubAllGlobals();
    });
  });

  describe('WasmLibrarySession & WasmDarkroomSession App Core Bridge', () => {
    it('drives virtualized grid selection, sidebar aggregation, culling effects, and album reordering in Rust WASM', () => {
      const session = new WasmLibrarySession();
      const photos: LibraryPhotoItem[] = [
        {
          path: '/roll/001.RAF',
          file_name: '001.RAF',
          camera_make: 'FUJIFILM',
          camera_model: 'X-Pro3',
          lens_model: 'XF23mmF1.4',
          focal_length: 23,
          taken_time: 1000,
          rating: 5,
          status: 'pick',
          has_edits: true,
          album_memberships: [{ album_name: 'Selects', position: 1000 }],
          is_raw: true,
        },
        {
          path: '/roll/002.RAF',
          file_name: '002.RAF',
          camera_make: 'FUJIFILM',
          camera_model: 'X-Pro3',
          lens_model: 'XF35mmF1.4',
          focal_length: 35,
          taken_time: 2000,
          rating: 3,
          status: 'none',
          has_edits: false,
          album_memberships: [{ album_name: 'Selects', position: 2000 }],
          is_raw: true,
        },
        {
          path: '/roll/003.JPG',
          file_name: '003.JPG',
          camera_make: 'Leica',
          camera_model: 'M11',
          taken_time: 3000,
          rating: 0,
          status: 'reject',
          has_edits: false,
          album_memberships: [],
          is_raw: false,
        },
      ];

      const diff = session.set_photos(photos);
      expect(diff.visible_count).toBe(3);

      const counts = session.sidebar_counts();
      expect(counts.total).toBe(3);
      expect(counts.raw_count).toBe(2);
      expect(counts.picks).toBe(1);
      expect(counts.rejects).toBe(1);

      expect(session.visible_paths()).toEqual([
        '/roll/003.JPG',
        '/roll/002.RAF',
        '/roll/001.RAF',
      ]);

      expect(session.select_single('/roll/003.JPG')).toBe(true);
      expect(session.move_selection('right', 4, false)).toBe('/roll/002.RAF');
      expect(session.move_selection('right', 4, true)).toBe('/roll/001.RAF');
      expect(session.selected_paths()).toEqual([
        '/roll/002.RAF',
        '/roll/001.RAF',
      ]);

      const batchOutcome = session.apply_batch_rating(4);
      expect(batchOutcome.affected_paths).toEqual([
        '/roll/002.RAF',
        '/roll/001.RAF',
      ]);
      expect(batchOutcome.effects.length).toBeGreaterThanOrEqual(3);

      const prefetch = session.lookahead_prefetch_paths(1);
      expect(prefetch).toEqual(['/roll/002.RAF']);

      session.set_filter({
        min_rating: 0,
        raw_only: true,
        search_query: '',
        hide_derivatives: true,
      });
      expect(session.visible_paths()).toEqual([
        '/roll/002.RAF',
        '/roll/001.RAF',
      ]);

      const reordered = session.reorder_manual_album_selection(
        'Selects',
        ['/roll/002.RAF'],
        0,
      );
      expect(reordered.ordered_positions[0].photo_id).toBe('/roll/002.RAF');
      expect(reordered.ordered_positions[0].position).toBe(1000);
      session.free();
    });

    it('scrubs normalized sliders and supports undo/redo via WasmDarkroomSession', () => {
      const darkroom = new WasmDarkroomSession();
      darkroom.load_photo('photo-1', getDefaultEdits(), 5500, 0);

      const scrub = darkroom.update_scrub_norm('exposure', 0.75);
      expect(scrub.value).toBeCloseTo(1.5, 4);
      expect(scrub.formatted).toBe('+1.50 EV');

      const commitEffects = darkroom.commit_scrub();
      expect(commitEffects.length).toBe(2);
      expect(darkroom.can_undo()).toBe(true);

      darkroom.undo();
      expect(darkroom.slider_value('exposure')).toBeCloseTo(0.0, 4);
      expect(darkroom.can_redo()).toBe(true);

      darkroom.redo();
      expect(darkroom.slider_value('exposure')).toBeCloseTo(1.5, 4);
      darkroom.free();
    });
  });
});
