/**
 * InspectorSyncController
 *
 * Encapsulates the Inspector sidebar controls:
 * - Slider scrubbing state machine (pointerdown, pointermove, shift fine-drag, double-click reset)
 * - Perceptual Mired non-linear temperature mapping
 * - Workspace tabs (Light, Color, Detail, Emulsion, Info)
 * - Tone profile, Emulsion archetype, Print media, Enlarger filter selects
 * - Tone curve channel switching and point synchronization
 * - IPTC metadata text inputs and sidecar persistence
 * - Emulsion workspace conditional visibility
 */

import type { AdjustmentDescriptor, SliderSpec } from 'firstproof-wasm';
import {
  convert_kelvin_to_mired_norm,
  convert_mired_norm_to_kelvin,
  get_all_adjustments,
  get_all_slider_specs,
  slider_default_norm,
  slider_format_value,
  slider_norm_to_value,
  slider_value_to_norm,
} from 'firstproof-wasm';
import type { ToneCurveWidget } from '../ToneCurveWidget';
import type {
  EditSettingsPayload,
  EmulsionArchetype,
  EmulsionFormat,
  EmulsionGrainMode,
  EnlargerFilterMode,
  LensCorrectionCoefficients,
  PrintMediaMode,
  RemjetBackingMode,
} from '../WasmBridge';

const SLIDER_SPEC_KEYS: Record<string, string> = {
  exposure: 'exposure',
  contrast: 'contrast',
  highlights: 'highlights',
  shadows: 'shadows',
  whites: 'whites',
  blacks: 'blacks',
  temp: 'temperature',
  tint: 'tint',
  vibrance: 'vibrance',
  saturation: 'saturation',
  'deep-blue': 'deep_blue',
  foliage: 'foliage',
  'emulsion-exp': 'emulsion_exposure',
  'paper-grade': 'print_paper_grade',
  'process-depth': 'print_process_depth',
  'sharpen-amount': 'sharpening_amount',
  'sharpen-radius': 'sharpening_radius',
  'sharpen-masking': 'sharpening_masking',
  'noise-reduction': 'noise_reduction',
  'defringe-amount': 'defringe_amount',
  'grain-scale': 'grain_scale',
  'grain-size': 'grain_size',
  'grain-amount': 'grain_amount',
  'shadow-hue': 'split_toning_shadow_hue',
  'shadow-sat': 'split_toning_shadow_sat',
  'highlight-hue': 'split_toning_highlight_hue',
  'highlight-sat': 'split_toning_highlight_sat',
  'split-balance': 'split_toning_balance',
};

export const CALIBRATED_GRAIN_DEFAULTS: Record<
  string,
  { size: number; amount: number }
> = {
  AshigaraChrome50: { size: 0.55, amount: 0.45 },
  RochesterK14Chrome64: { size: 0.7, amount: 0.6 },
  LiguriaCinema80: { size: 0.75, amount: 0.65 },
  LeverkusenPortrait160: { size: 0.8, amount: 0.7 },
  CambridgeDiffusion100: { size: 0.85, amount: 0.5 },
  AshigaraPortrait400: { size: 0.95, amount: 0.75 },
  RochesterPortrait400: { size: 1.0, amount: 0.8 },
  BaodingSilver100: { size: 1.05, amount: 1.0 },
  RochesterCinema500: { size: 1.25, amount: 1.1 },
  MobberleySilver400: { size: 1.35, amount: 1.2 },
};

export interface ActiveSliderScrub {
  id: string;
  prop?: keyof EditSettingsPayload;
  input: HTMLInputElement;
  label: HTMLElement;
  format: (v: number) => string;
  isTemp?: boolean;
  initialValue: number;
  initialInputValue: string;
  startClientX: number;
  startInputVal: number;
  min: number;
  max: number;
}

export interface InspectorDelegate {
  getEdits: () => EditSettingsPayload;
  renderCanvas: () => void;
  autoSaveSidecar: () => void;
  isCurrentPhotoRaw: () => boolean;
  getDefaultEdits: () => EditSettingsPayload;
  getCurveWidget: () => ToneCurveWidget;
  getRating: () => number;
  getStatus: () => string;
  getActiveIndex: () => number;
  updateRatingFlagBadge?: (idx: number, rating: number, status: string) => void;
  onResetAllEdits?: () => void;
  scheduleHistogramUpdate?: () => void;
}

export class InspectorSyncController {
  private delegate: InspectorDelegate;
  private activeScrub: ActiveSliderScrub | null = null;
  private isBound: boolean = false;
  private descriptors = new Map<string, AdjustmentDescriptor>();
  private sliderSpecs = new Map<string, SliderSpec>();
  private sliderFormatters = new Map<string, (val: number) => string>();

  private boundPointerUp: () => void;
  private boundPointerCancel: () => void;

  constructor(delegate: InspectorDelegate) {
    this.delegate = delegate;
    this.initDescriptors();
    this.boundPointerUp = () => this.handleGlobalPointerUp();
    this.boundPointerCancel = () => this.handleGlobalPointerCancel();
  }

  public getDescriptor(id: string): AdjustmentDescriptor | undefined {
    return this.descriptors.get(id);
  }

  public getSliderSpec(key: string): SliderSpec | undefined {
    return this.sliderSpecs.get(key);
  }

  private initDescriptors(): void {
    const all = get_all_adjustments() as AdjustmentDescriptor[];
    for (const desc of all) {
      this.descriptors.set(desc.id, desc);
    }
    const specs = get_all_slider_specs() as SliderSpec[];
    for (const spec of specs) {
      this.sliderSpecs.set(spec.key, spec);
    }
  }

  public hasActiveScrub(): boolean {
    return this.activeScrub !== null;
  }

  public rollbackActiveScrub(): void {
    if (!this.activeScrub) return;
    const scrub = this.activeScrub;
    const edits = this.delegate.getEdits();
    scrub.input.value = scrub.initialInputValue;

    if (scrub.isTemp) {
      edits.temperature = scrub.initialValue;
      scrub.label.innerText = slider_format_value(
        'temperature',
        scrub.initialValue,
      );
    } else if (scrub.prop) {
      (edits[scrub.prop] as number) = scrub.initialValue;
      scrub.label.innerText = scrub.format(scrub.initialValue);
      if ((scrub.prop as string).startsWith('split_toning_')) {
        this.updateSplitToningHint();
      }
    }
    this.delegate.renderCanvas();
    scrub.input.blur();
    this.activeScrub = null;
  }

  public commitActiveScrub(): void {
    if (this.activeScrub) {
      this.delegate.autoSaveSidecar();
      this.activeScrub = null;
    }
  }

  // --- Perceptual Mired Non-Linear Mapping ---
  // Human color perception of blackbody temperature is linear in Mireds (10^6 / K), not linear Kelvin.
  // 2000 K  -> 500 Mireds (pos = 0.0)
  // 5500 K  -> 181.8 Mireds (pos = 0.707)
  // 20000 K -> 50 Mireds (pos = 1.0)
  public kelvinToMiredPos(kelvin: number): number {
    return convert_kelvin_to_mired_norm(kelvin);
  }

  public miredPosToKelvin(pos: number): number {
    return convert_mired_norm_to_kelvin(pos);
  }

  public bind(): void {
    if (this.isBound) return;

    // 1. Standard Sliders
    this.bindStandardSliders();

    // 2. Temperature Slider (Mired)
    this.bindTemperatureSlider();

    // 3. Dropdown Selects
    this.bindSelects();

    // 4. Tone Curve Channel Controls
    this.bindCurveControls();

    // 5. Workspace Tab Buttons
    this.bindTabButtons();

    // 5b. Lens Correction Toggles (Optics Workspace)
    this.bindLensCorrectionToggles();

    // 6. Metadata Inputs
    this.bindMetadataInputs();

    // 7. Global pointer release / cancellation
    window.addEventListener('pointerup', this.boundPointerUp);
    window.addEventListener('pointercancel', this.boundPointerCancel);

    this.isBound = true;
  }

  public unbind(): void {
    if (!this.isBound) return;
    window.removeEventListener('pointerup', this.boundPointerUp);
    window.removeEventListener('pointercancel', this.boundPointerCancel);
    this.isBound = false;
  }

  public selectInspectorTab(tab: string): void {
    const tabBtns = document.querySelectorAll('.seg-btn');
    tabBtns.forEach((b) => {
      const isMatch = b.getAttribute('data-tab') === tab;
      b.classList.toggle('active', isMatch);
      b.setAttribute('aria-selected', isMatch ? 'true' : 'false');
    });

    const panels = document.querySelectorAll('.workspace-panel');
    panels.forEach((p) => {
      p.classList.toggle('hidden', p.id !== `tab-${tab}`);
    });
  }

  public updateSplitToningHint(): void {
    const edits = this.delegate.getEdits();
    const hasSplitToning =
      edits.split_toning_shadow_sat > 0 || edits.split_toning_highlight_sat > 0;
    const hintEl = document.getElementById('hint-split-toning');
    if (hintEl) {
      hintEl.innerText = hasSplitToning ? 'Active' : 'Off';
      hintEl.classList.toggle('active', hasSplitToning);
    }
  }

  public updateEmulsionWorkspaceVisibility(): void {
    const edits = this.delegate.getEdits();

    // 1. Push / Pull exposure slider only visible when an emulsion archetype is selected
    const hasEmulsion = edits.emulsion_archetype !== 'None';
    const rowEmulsionExp = document.getElementById('row-emulsion-exp');
    if (rowEmulsionExp) {
      rowEmulsionExp.classList.toggle('hidden', !hasEmulsion);
    }

    // 2. Carbon Rem-Jet backing only visible when RochesterCinema500 is selected
    const hasRemjet = edits.emulsion_archetype === 'RochesterCinema500';
    const rowRemjet = document.getElementById('row-remjet-backing');
    if (rowRemjet) {
      rowRemjet.classList.toggle('hidden', !hasRemjet);
    }

    // 3. Grain sliders only visible when grain resynthesis mode is enabled
    const hasGrain =
      edits.emulsion_grain_mode && edits.emulsion_grain_mode !== 'Off';
    const rowGrainScale = document.getElementById('row-grain-scale');
    if (rowGrainScale) {
      rowGrainScale.classList.toggle('hidden', !hasGrain);
    }
    const rowGrainSize = document.getElementById('row-grain-size');
    if (rowGrainSize) {
      rowGrainSize.classList.toggle('hidden', !hasGrain);
    }
    const rowGrainAmount = document.getElementById('row-grain-amount');
    if (rowGrainAmount) {
      rowGrainAmount.classList.toggle('hidden', !hasGrain);
    }

    // 3. Optical enlarger filter only visible when monochrome media/stock is selected
    const isMonochrome =
      edits.print_media === 'BarytaSilverGelatin' ||
      edits.print_media === 'WarmtoneChlorobromide' ||
      edits.print_media === 'PlatinumPalladium' ||
      edits.print_media === 'Cyanotype' ||
      edits.print_media === 'BamakoSilverContact' ||
      edits.emulsion_archetype === 'MobberleySilver400' ||
      edits.emulsion_archetype === 'LiguriaCinema80' ||
      edits.emulsion_archetype === 'BaodingSilver100';

    const rowFilter = document.getElementById('row-enlarger-filter');
    if (rowFilter) {
      rowFilter.classList.toggle('hidden', !isMonochrome);
    }

    // 3. Print media sliders only visible when print media is selected
    const hasPrintMedia = edits.print_media !== 'None';
    const sectionPrintSliders = document.getElementById(
      'section-print-media-sliders',
    );
    if (sectionPrintSliders) {
      sectionPrintSliders.classList.toggle('hidden', !hasPrintMedia);
    }

    // 4. Contextual Film Format Gate vs Instant Print Format for Polaroid
    const isInstant = edits.emulsion_archetype === 'CambridgeDiffusion100';
    const labelFormat = document.getElementById('label-emulsion-format');
    const selectFormat = document.getElementById(
      'select-emulsion-format',
    ) as HTMLSelectElement | null;
    if (labelFormat) {
      labelFormat.textContent = isInstant
        ? 'Instant Print Format'
        : 'Film Format Gate';
    }
    if (selectFormat) {
      const isCurrentlyInstant =
        selectFormat.getAttribute('data-mode') === 'instant';
      if (isInstant && !isCurrentlyInstant) {
        selectFormat.setAttribute('data-mode', 'instant');
        selectFormat.innerHTML = `
          <option value="Format35mm" selected>Standard Frame (SX-70 / 600 / Packfilm)</option>
          <option value="Format120">4x5 Large Format Sheet (Type 59)</option>
          <option value="Format4x5">8x10 Studio Sheet (Type 809)</option>
        `;
        if (
          edits.emulsion_format === 'Super8' ||
          edits.emulsion_format === 'Format16mm' ||
          !edits.emulsion_format
        ) {
          edits.emulsion_format = 'Format35mm';
        }
        selectFormat.value = edits.emulsion_format;
      } else if (!isInstant && isCurrentlyInstant) {
        selectFormat.setAttribute('data-mode', 'film');
        selectFormat.innerHTML = `
          <option value="Super8">Super 8 (7.3x Magnification)</option>
          <option value="Format16mm">16mm Cinema (3.4x Magnification)</option>
          <option value="Format35mm" selected>35mm Still Frame (1.0x Baseline)</option>
          <option value="Format120">120 Medium Format / 6x7 (0.48x)</option>
          <option value="Format4x5">4x5 Large Format Sheet (0.28x)</option>
        `;
        selectFormat.value = edits.emulsion_format || 'Format35mm';
      }
    }
  }

  private setDomainSliderUI(domId: string, specKey: string, val: number): void {
    const input = document.getElementById(
      `slider-${domId}`,
    ) as HTMLInputElement | null;
    const label = document.getElementById(`val-${domId}`) as HTMLElement | null;
    if (input && label) {
      input.value = slider_value_to_norm(specKey, val).toFixed(4);
      label.innerText = slider_format_value(specKey, val);
    }
  }

  public syncSliderUI(): void {
    const edits = this.delegate.getEdits();

    const setVal = (id: string, val: number | undefined) => {
      if (val === undefined) return;
      const specKey = SLIDER_SPEC_KEYS[id];
      if (!specKey) return;
      this.setDomainSliderUI(id, specKey, val);
    };

    setVal('exposure', edits.exposure);
    setVal('contrast', edits.contrast);
    setVal('highlights', edits.highlights);
    setVal('shadows', edits.shadows);
    setVal('whites', edits.whites);
    setVal('blacks', edits.blacks);
    setVal('temp', edits.temperature);

    setVal('tint', edits.tint);
    setVal('vibrance', edits.vibrance);
    setVal('saturation', edits.saturation);
    setVal('deep-blue', edits.deep_blue);
    setVal('foliage', edits.foliage);
    setVal('emulsion-exp', edits.emulsion_exposure);
    setVal('grain-scale', edits.grain_scale);
    setVal('grain-size', edits.grain_size);
    setVal('grain-amount', edits.grain_amount);
    setVal('paper-grade', edits.print_paper_grade);
    setVal('process-depth', edits.print_process_depth);
    setVal('sharpen-amount', edits.sharpening_amount);
    setVal('sharpen-radius', edits.sharpening_radius);
    setVal('sharpen-masking', edits.sharpening_masking);
    setVal('noise-reduction', edits.noise_reduction);
    setVal('defringe-amount', edits.defringe_amount);

    const toggleDist = document.getElementById(
      'toggle-distortion',
    ) as HTMLInputElement | null;
    if (toggleDist) toggleDist.checked = edits.lens_correction_enabled ?? false;

    const toggleTca = document.getElementById(
      'toggle-tca',
    ) as HTMLInputElement | null;
    if (toggleTca) toggleTca.checked = edits.tca_correction_enabled ?? true;

    const toggleVig = document.getElementById(
      'toggle-vignetting',
    ) as HTMLInputElement | null;
    if (toggleVig)
      toggleVig.checked = edits.vignetting_correction_enabled ?? false;

    setVal('shadow-hue', edits.split_toning_shadow_hue);
    setVal('shadow-sat', edits.split_toning_shadow_sat);
    setVal('highlight-hue', edits.split_toning_highlight_hue);
    setVal('highlight-sat', edits.split_toning_highlight_sat);
    setVal('split-balance', edits.split_toning_balance);

    this.updateSplitToningHint();

    const selectEmulsion = document.getElementById(
      'select-emulsion',
    ) as HTMLSelectElement | null;
    if (selectEmulsion && edits.emulsion_archetype) {
      selectEmulsion.value = edits.emulsion_archetype;
    }

    this.updateEmulsionWorkspaceVisibility();

    const selectFormat = document.getElementById(
      'select-emulsion-format',
    ) as HTMLSelectElement | null;
    if (selectFormat && edits.emulsion_format) {
      selectFormat.value = edits.emulsion_format;
    }
    const selectRemjet = document.getElementById(
      'select-remjet-backing',
    ) as HTMLSelectElement | null;
    if (selectRemjet && edits.remjet_backing) {
      selectRemjet.value = edits.remjet_backing;
    }
    const selectGrainMode = document.getElementById(
      'select-emulsion-grain-mode',
    ) as HTMLSelectElement | null;
    if (selectGrainMode && edits.emulsion_grain_mode) {
      selectGrainMode.value = edits.emulsion_grain_mode;
    }
    const toggleGrain = document.getElementById(
      'toggle-emulsion-grain',
    ) as HTMLInputElement | null;
    if (toggleGrain) {
      toggleGrain.checked = Boolean(
        edits.emulsion_grain_mode && edits.emulsion_grain_mode !== 'Off',
      );
    }
    const selectPrint = document.getElementById(
      'select-print-media',
    ) as HTMLSelectElement | null;
    if (selectPrint && edits.print_media) {
      selectPrint.value = edits.print_media;
    }
    const selectFilter = document.getElementById(
      'select-enlarger-filter',
    ) as HTMLSelectElement | null;
    if (selectFilter) {
      selectFilter.value = edits.enlarger_filter ?? 'NeutralPanchromatic';
    }

    if (edits.curves) {
      const widget = this.delegate.getCurveWidget();
      if (widget) {
        widget.setPoints(edits.curves);
      }
    }
  }

  public syncRatingFlagUI(
    rating: number,
    status: string,
    activeIdx: number,
  ): void {
    const starBtns = document.querySelectorAll('.star-btn');
    starBtns.forEach((btn, idx) => {
      btn.classList.toggle('active', idx < rating);
    });

    const btnPick = document.getElementById('btn-pick');
    const btnReject = document.getElementById('btn-reject');
    if (btnPick) btnPick.classList.toggle('active', status === 'Pick');
    if (btnReject) btnReject.classList.toggle('active', status === 'Reject');

    if (activeIdx >= 0) {
      this.delegate.updateRatingFlagBadge?.(activeIdx, rating, status);
    }
  }

  // --- Private Binding Helpers ---

  private bindStandardSliders(): void {
    const bindSlider = (
      id: string,
      prop: keyof EditSettingsPayload,
      specKey: string,
      customDefaultVal?: () => number,
    ) => {
      const input = document.getElementById(
        `slider-${id}`,
      ) as HTMLInputElement | null;
      const label = document.getElementById(`val-${id}`) as HTMLElement | null;
      const rowLabel = input?.closest('.slider-row')?.querySelector('label');

      const spec = this.sliderSpecs.get(specKey);
      const defaultNorm = slider_default_norm(specKey);

      if (input) {
        input.min = '0';
        input.max = '1';
        input.step = '0.001';
        input.dataset.defaultNorm = defaultNorm.toFixed(4);
        input.dataset.specKey = specKey;
      }

      const format = (val: number) => slider_format_value(specKey, val);
      this.sliderFormatters.set(id, format);

      if (input && label) {
        input.addEventListener('pointerdown', (e: PointerEvent) => {
          const edits = this.delegate.getEdits();
          this.activeScrub = {
            id,
            prop,
            input,
            label,
            format,
            isTemp: false,
            initialValue: edits[prop] as number,
            initialInputValue: input.value,
            startClientX: e.clientX,
            startInputVal: parseFloat(input.value),
            min: 0.0,
            max: 1.0,
          };
        });

        input.addEventListener('pointermove', (e: PointerEvent) => {
          if (
            this.activeScrub &&
            this.activeScrub.input === input &&
            e.buttons === 1 &&
            e.shiftKey
          ) {
            const rect = input.getBoundingClientRect();
            const width = rect.width || 150;
            const deltaX = e.clientX - this.activeScrub.startClientX;
            const fineNorm = Math.min(
              1.0,
              Math.max(
                0.0,
                this.activeScrub.startInputVal + (deltaX / width) * 0.1,
              ),
            );
            input.value = fineNorm.toFixed(4);
            const domainVal = slider_norm_to_value(specKey, fineNorm);
            const edits = this.delegate.getEdits();
            (edits[prop] as number) = domainVal;
            label.innerText = format(domainVal);
            if ((prop as string).startsWith('split_toning_')) {
              this.updateSplitToningHint();
            }
            this.delegate.renderCanvas();
          }
        });

        input.addEventListener('input', (e: Event) => {
          if ('shiftKey' in e && (e as unknown as MouseEvent).shiftKey) return;
          const norm = parseFloat(input.value);
          const domainVal = slider_norm_to_value(specKey, norm);
          const edits = this.delegate.getEdits();
          (edits[prop] as number) = domainVal;
          label.innerText = format(domainVal);
          if ((prop as string).startsWith('split_toning_')) {
            this.updateSplitToningHint();
          }
          this.delegate.renderCanvas();
        });

        input.addEventListener('change', () => this.delegate.autoSaveSidecar());

        const resetFn = () => {
          const resolvedDefault = customDefaultVal
            ? customDefaultVal()
            : (spec?.default ?? slider_norm_to_value(specKey, defaultNorm));
          input.value = slider_value_to_norm(specKey, resolvedDefault).toFixed(
            4,
          );
          const edits = this.delegate.getEdits();
          (edits[prop] as number) = resolvedDefault;
          label.innerText = format(resolvedDefault);
          if ((prop as string).startsWith('split_toning_')) {
            this.updateSplitToningHint();
          }
          this.delegate.renderCanvas();
          this.delegate.autoSaveSidecar();
        };

        input.addEventListener('dblclick', resetFn);
        rowLabel?.addEventListener('dblclick', resetFn);
      }
    };

    bindSlider('exposure', 'exposure', 'exposure');
    bindSlider('contrast', 'contrast', 'contrast');
    bindSlider('highlights', 'highlights', 'highlights');
    bindSlider('shadows', 'shadows', 'shadows');
    bindSlider('whites', 'whites', 'whites');
    bindSlider('blacks', 'blacks', 'blacks');

    bindSlider('tint', 'tint', 'tint');
    bindSlider('vibrance', 'vibrance', 'vibrance');
    bindSlider('saturation', 'saturation', 'saturation');
    bindSlider('deep-blue', 'deep_blue', 'deep_blue');
    bindSlider('foliage', 'foliage', 'foliage');
    bindSlider('emulsion-exp', 'emulsion_exposure', 'emulsion_exposure');

    bindSlider('paper-grade', 'print_paper_grade', 'print_paper_grade');
    bindSlider('process-depth', 'print_process_depth', 'print_process_depth');

    bindSlider('sharpen-amount', 'sharpening_amount', 'sharpening_amount');
    bindSlider('sharpen-radius', 'sharpening_radius', 'sharpening_radius');
    bindSlider('sharpen-masking', 'sharpening_masking', 'sharpening_masking');
    bindSlider('noise-reduction', 'noise_reduction', 'noise_reduction');
    bindSlider('defringe-amount', 'defringe_amount', 'defringe_amount');

    bindSlider('grain-scale', 'grain_scale', 'grain_scale');
    bindSlider('grain-size', 'grain_size', 'grain_size', () => {
      const edits = this.delegate.getEdits();
      const def = edits.emulsion_archetype
        ? CALIBRATED_GRAIN_DEFAULTS[edits.emulsion_archetype]
        : null;
      return def ? def.size : 1.0;
    });
    bindSlider('grain-amount', 'grain_amount', 'grain_amount', () => {
      const edits = this.delegate.getEdits();
      const def = edits.emulsion_archetype
        ? CALIBRATED_GRAIN_DEFAULTS[edits.emulsion_archetype]
        : null;
      return def ? def.amount : 1.0;
    });
    bindSlider(
      'shadow-hue',
      'split_toning_shadow_hue',
      'split_toning_shadow_hue',
    );
    bindSlider(
      'shadow-sat',
      'split_toning_shadow_sat',
      'split_toning_shadow_sat',
    );
    bindSlider(
      'highlight-hue',
      'split_toning_highlight_hue',
      'split_toning_highlight_hue',
    );
    bindSlider(
      'highlight-sat',
      'split_toning_highlight_sat',
      'split_toning_highlight_sat',
    );
    bindSlider('split-balance', 'split_toning_balance', 'split_toning_balance');
  }

  private bindTemperatureSlider(): void {
    const tempInput = document.getElementById(
      'slider-temp',
    ) as HTMLInputElement;
    const tempLabel = document.getElementById('val-temp') as HTMLElement;
    const tempRowLabel = tempInput
      ?.closest('.slider-row')
      ?.querySelector('label');
    const formatTemp = (v: number) => slider_format_value('temperature', v);
    this.sliderFormatters.set('temp', formatTemp);
    if (tempInput && tempLabel) {
      const defaultNorm = slider_default_norm('temperature');
      tempInput.min = '0';
      tempInput.max = '1';
      tempInput.step = '0.001';
      tempInput.dataset.defaultNorm = defaultNorm.toFixed(4);
      tempInput.dataset.specKey = 'temperature';

      tempInput.addEventListener('pointerdown', (e: PointerEvent) => {
        const edits = this.delegate.getEdits();
        this.activeScrub = {
          id: 'temp',
          input: tempInput,
          label: tempLabel,
          format: formatTemp,
          isTemp: true,
          initialValue: edits.temperature,
          initialInputValue: tempInput.value,
          startClientX: e.clientX,
          startInputVal: parseFloat(tempInput.value),
          min: 0.0,
          max: 1.0,
        };
      });

      tempInput.addEventListener('pointermove', (e: PointerEvent) => {
        if (
          this.activeScrub &&
          this.activeScrub.input === tempInput &&
          e.buttons === 1 &&
          e.shiftKey
        ) {
          const rect = tempInput.getBoundingClientRect();
          const width = rect.width || 150;
          const deltaX = e.clientX - this.activeScrub.startClientX;
          const finePos = Math.min(
            1.0,
            Math.max(
              0.0,
              this.activeScrub.startInputVal + (deltaX / width) * 0.1,
            ),
          );
          tempInput.value = finePos.toFixed(4);
          const kelvin = slider_norm_to_value('temperature', finePos);
          const edits = this.delegate.getEdits();
          edits.temperature = kelvin;
          tempLabel.innerText = formatTemp(kelvin);
          const wbSelect = document.getElementById(
            'select-wb-preset',
          ) as HTMLSelectElement | null;
          if (wbSelect) wbSelect.value = 'Custom';
          this.delegate.renderCanvas();
        }
      });

      tempInput.addEventListener('input', (e: Event) => {
        if ('shiftKey' in e && (e as unknown as MouseEvent).shiftKey) return;
        const pos = parseFloat(tempInput.value);
        const kelvin = slider_norm_to_value('temperature', pos);
        const edits = this.delegate.getEdits();
        edits.temperature = kelvin;
        tempLabel.innerText = formatTemp(kelvin);
        const wbSelect = document.getElementById(
          'select-wb-preset',
        ) as HTMLSelectElement | null;
        if (wbSelect) wbSelect.value = 'Custom';
        this.delegate.renderCanvas();
      });

      tempInput.addEventListener('change', () =>
        this.delegate.autoSaveSidecar(),
      );

      const tempSpec = this.sliderSpecs.get('temperature');
      const defaultKelvin = tempSpec ? tempSpec.default : 5500.0;
      const resetTemp = () => {
        const edits = this.delegate.getEdits();
        edits.temperature = defaultKelvin;
        tempInput.value = slider_value_to_norm(
          'temperature',
          defaultKelvin,
        ).toFixed(4);
        tempLabel.innerText = formatTemp(defaultKelvin);
        const wbSelect = document.getElementById(
          'select-wb-preset',
        ) as HTMLSelectElement | null;
        if (wbSelect) wbSelect.value = 'Daylight';
        this.delegate.renderCanvas();
        this.delegate.autoSaveSidecar();
      };

      tempInput.addEventListener('dblclick', resetTemp);
      tempRowLabel?.addEventListener('dblclick', resetTemp);
    }
  }

  private applyCalibratedGrainDefaults(
    edits: EditSettingsPayload,
    onlyIfBaseline: boolean,
  ): void {
    const archetype = edits.emulsion_archetype;
    if (!archetype || archetype === 'None') return;
    const defaults = CALIBRATED_GRAIN_DEFAULTS[archetype];
    if (!defaults) return;
    if (
      onlyIfBaseline &&
      !(
        (edits.grain_size === 1.0 || edits.grain_size === undefined) &&
        (edits.grain_amount === 1.0 || edits.grain_amount === undefined)
      )
    ) {
      return;
    }
    edits.grain_size = defaults.size;
    edits.grain_amount = defaults.amount;
    this.setDomainSliderUI('grain-size', 'grain_size', defaults.size);
    this.setDomainSliderUI('grain-amount', 'grain_amount', defaults.amount);
  }

  private bindSelects(): void {
    const selectEmulsion = document.getElementById(
      'select-emulsion',
    ) as HTMLSelectElement | null;
    selectEmulsion?.addEventListener('change', (e) => {
      const edits = this.delegate.getEdits();
      const archetype = (e.target as HTMLSelectElement)
        .value as EmulsionArchetype;
      edits.emulsion_archetype = archetype;

      // Auto-initialize grain_size and grain_amount from calibrated defaults,
      // while leaving grain toggle cleanly opt-in (never forcing grain ON by default)
      this.applyCalibratedGrainDefaults(edits, false);

      this.updateEmulsionWorkspaceVisibility();
      this.delegate.renderCanvas();
      this.delegate.autoSaveSidecar();
    });

    const selectFormat = document.getElementById(
      'select-emulsion-format',
    ) as HTMLSelectElement | null;
    selectFormat?.addEventListener('change', (e) => {
      const edits = this.delegate.getEdits();
      edits.emulsion_format = (e.target as HTMLSelectElement)
        .value as EmulsionFormat;
      this.delegate.renderCanvas();
      this.delegate.autoSaveSidecar();
    });

    const selectRemjet = document.getElementById(
      'select-remjet-backing',
    ) as HTMLSelectElement | null;
    selectRemjet?.addEventListener('change', (e) => {
      const edits = this.delegate.getEdits();
      edits.remjet_backing = (e.target as HTMLSelectElement)
        .value as RemjetBackingMode;
      this.delegate.renderCanvas();
      this.delegate.autoSaveSidecar();
    });

    const selectGrainMode = document.getElementById(
      'select-emulsion-grain-mode',
    ) as HTMLSelectElement | null;
    selectGrainMode?.addEventListener('change', (e) => {
      const edits = this.delegate.getEdits();
      const mode = (e.target as HTMLSelectElement).value as EmulsionGrainMode;
      edits.emulsion_grain_mode = mode;
      if (mode !== 'Off') {
        this.applyCalibratedGrainDefaults(edits, true);
      }
      this.updateEmulsionWorkspaceVisibility();
      this.delegate.renderCanvas();
      this.delegate.autoSaveSidecar();
    });

    const toggleGrain = document.getElementById(
      'toggle-emulsion-grain',
    ) as HTMLInputElement | null;
    toggleGrain?.addEventListener('change', (e) => {
      const edits = this.delegate.getEdits();
      const isChecked = (e.target as HTMLInputElement).checked;
      const mode = isChecked ? 'SeedFromSensor' : 'Off';
      edits.emulsion_grain_mode = mode;
      if (selectGrainMode) {
        selectGrainMode.value = mode;
      }
      if (isChecked) {
        this.applyCalibratedGrainDefaults(edits, true);
      }
      this.updateEmulsionWorkspaceVisibility();
      this.delegate.renderCanvas();
      this.delegate.autoSaveSidecar();
    });

    const selectPrint = document.getElementById(
      'select-print-media',
    ) as HTMLSelectElement | null;
    selectPrint?.addEventListener('change', (e) => {
      const edits = this.delegate.getEdits();
      edits.print_media = (e.target as HTMLSelectElement)
        .value as PrintMediaMode;
      this.updateEmulsionWorkspaceVisibility();
      this.delegate.renderCanvas();
      this.delegate.autoSaveSidecar();
    });

    const selectFilter = document.getElementById(
      'select-enlarger-filter',
    ) as HTMLSelectElement | null;
    selectFilter?.addEventListener('change', (e) => {
      const edits = this.delegate.getEdits();
      edits.enlarger_filter = (e.target as HTMLSelectElement)
        .value as EnlargerFilterMode;
      this.delegate.renderCanvas();
      this.delegate.autoSaveSidecar();
    });
  }

  private bindCurveControls(): void {
    const channelBtns = document.querySelectorAll('.channel-btn');
    channelBtns.forEach((btn) => {
      btn.addEventListener('click', (e) => {
        channelBtns.forEach((b) => {
          b.classList.remove('active');
        });
        const target = e.target as HTMLElement;
        target.classList.add('active');
        const channel = target.getAttribute('data-channel') as
          | 'master'
          | 'red'
          | 'green'
          | 'blue';
        const widget = this.delegate.getCurveWidget();
        if (widget && channel) widget.setChannel(channel);
      });
    });

    const btnResetCurve = document.getElementById('btn-reset-curve');
    btnResetCurve?.addEventListener('click', () => {
      const widget = this.delegate.getCurveWidget();
      if (widget) widget.resetCurrentChannel();
    });
  }

  private bindTabButtons(): void {
    const tabBtns = document.querySelectorAll('.seg-btn');
    tabBtns.forEach((btn) => {
      btn.addEventListener('click', () => {
        const tab = btn.getAttribute('data-tab');
        if (tab) this.selectInspectorTab(tab);
      });
    });

    const btnResetAll = document.getElementById('btn-reset-all');
    btnResetAll?.addEventListener('click', () => {
      if (this.delegate.onResetAllEdits) {
        this.delegate.onResetAllEdits();
      }
    });
  }

  private bindMetadataInputs(): void {
    const metaInputs = [
      'meta-input-title',
      'meta-input-caption',
      'meta-input-creator',
      'meta-input-keywords',
    ];
    for (const id of metaInputs) {
      const el = document.getElementById(id);
      if (el) {
        el.addEventListener('change', () => this.delegate.autoSaveSidecar());
      }
    }
  }

  public updateLensCorrectionUI(
    coeffs: LensCorrectionCoefficients | null,
    lensModel?: string,
  ): void {
    const toggleDist = document.getElementById(
      'toggle-distortion',
    ) as HTMLInputElement | null;
    const toggleTca = document.getElementById(
      'toggle-tca',
    ) as HTMLInputElement | null;
    const toggleVig = document.getElementById(
      'toggle-vignetting',
    ) as HTMLInputElement | null;

    if (toggleDist) {
      toggleDist.disabled = !coeffs?.has_distortion;
    }
    if (toggleTca) {
      toggleTca.disabled = !coeffs?.has_tca;
    }
    if (toggleVig) {
      toggleVig.disabled = !coeffs?.has_vignetting;
    }

    const card = document.getElementById('lens-calibration-telemetry');
    const modelEl = document.getElementById('lens-telemetry-model');
    const distEl = document.getElementById('lens-telemetry-distortion');
    const tcaEl = document.getElementById('lens-telemetry-tca');
    const vigEl = document.getElementById('lens-telemetry-vignetting');

    if (card && modelEl && distEl && tcaEl && vigEl) {
      if (
        coeffs &&
        (coeffs.matched_model ||
          coeffs.has_distortion ||
          coeffs.has_tca ||
          coeffs.has_vignetting ||
          lensModel)
      ) {
        card.style.display = 'block';
        if (coeffs.matched_model) {
          modelEl.textContent = `Profile: ${coeffs.matched_model}`;
          distEl.style.display = '';
          tcaEl.style.display = '';
          vigEl.style.display = '';
          distEl.textContent = coeffs.has_distortion
            ? `Distortion: ${coeffs.distortion_model.toUpperCase()}`
            : 'Distortion: None';
          tcaEl.textContent = coeffs.has_tca
            ? 'Lateral CA: Calibrated'
            : 'Lateral CA: Uncalibrated (Use Defringe)';
          vigEl.textContent = coeffs.has_vignetting
            ? 'Vignetting: Calibrated'
            : 'Vignetting: Uncalibrated';
        } else {
          modelEl.textContent = lensModel || 'Unknown Lens';
          distEl.style.display = '';
          distEl.textContent = 'No Lensfun profile found';
          tcaEl.style.display = 'none';
          tcaEl.textContent = '';
          vigEl.style.display = 'none';
          vigEl.textContent = '';
        }
      } else {
        card.style.display = 'none';
      }
    }
  }

  private bindLensCorrectionToggles(): void {
    const toggleDist = document.getElementById(
      'toggle-distortion',
    ) as HTMLInputElement | null;
    toggleDist?.addEventListener('change', () => {
      const edits = this.delegate.getEdits();
      edits.lens_correction_enabled = toggleDist.checked;
      this.delegate.renderCanvas();
      this.delegate.scheduleHistogramUpdate?.();
      this.delegate.autoSaveSidecar();
    });

    const toggleTca = document.getElementById(
      'toggle-tca',
    ) as HTMLInputElement | null;
    toggleTca?.addEventListener('change', () => {
      const edits = this.delegate.getEdits();
      edits.tca_correction_enabled = toggleTca.checked;
      this.delegate.renderCanvas();
      this.delegate.scheduleHistogramUpdate?.();
      this.delegate.autoSaveSidecar();
    });

    const toggleVig = document.getElementById(
      'toggle-vignetting',
    ) as HTMLInputElement | null;
    toggleVig?.addEventListener('change', () => {
      const edits = this.delegate.getEdits();
      edits.vignetting_correction_enabled = toggleVig.checked;
      this.delegate.renderCanvas();
      this.delegate.scheduleHistogramUpdate?.();
      this.delegate.autoSaveSidecar();
    });
  }

  private handleGlobalPointerUp(): void {
    if (this.activeScrub) {
      this.delegate.autoSaveSidecar();
      this.activeScrub = null;
    }
  }

  private handleGlobalPointerCancel(): void {
    if (this.activeScrub) {
      this.rollbackActiveScrub();
    }
  }
}
