import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { EmulsionShowcaseController } from '../controllers/EmulsionShowcaseController';

describe('EmulsionShowcaseController', () => {
  let controller: EmulsionShowcaseController;

  beforeEach(() => {
    document.body.innerHTML = `
      <div id="emulsion-showcase">
        <img id="emulsion-showcase-img" src="/assets/emulsions/proof_agx.jpg" alt="AgX default" />
        <strong id="emulsion-recipe-stock">AgX Neutral Capture</strong>
        <span id="emulsion-recipe-process">Open-Domain Baseline</span>
        <p id="emulsion-recipe-summary">Default summary</p>
        <div id="emulsion-proof-list" role="group">
          <button
            type="button"
            id="opt-agx"
            class="emulsion-proof-option active"
            aria-pressed="true"
            data-proof-src="/assets/emulsions/proof_agx.jpg"
            data-proof-alt="AgX proof"
            data-proof-stock="AgX Neutral Capture"
            data-proof-process="Open-Domain Baseline"
            data-proof-summary="AgX summary text"
          >AgX</button>
          <button
            type="button"
            id="opt-chrome"
            class="emulsion-proof-option"
            aria-pressed="false"
            data-proof-src="/assets/emulsions/proof_chrome50.jpg"
            data-proof-alt="Chrome 50 proof"
            data-proof-stock="Ashigara Chrome 50"
            data-proof-process="E-6 Reversal Slide"
            data-proof-summary="Chrome 50 summary text"
          >Chrome 50</button>
          <button
            type="button"
            id="opt-baryta"
            class="emulsion-proof-option"
            aria-pressed="false"
            data-proof-src="/assets/emulsions/proof_baryta.jpg"
            data-proof-alt="Baryta proof"
            data-proof-stock="Mobberley 400 + Baryta Paper"
            data-proof-process="Panchromatic B&W · Silver Gelatin"
            data-proof-summary="Baryta summary text"
          >Baryta</button>
        </div>
      </div>
    `;
    controller = new EmulsionShowcaseController();
  });

  afterEach(() => {
    controller.unbind();
    document.body.innerHTML = '';
  });

  it('initializes with the active option and syncs image src, alt, and metadata', () => {
    const img = document.getElementById(
      'emulsion-showcase-img',
    ) as HTMLImageElement;
    const stock = document.getElementById('emulsion-recipe-stock');
    const summary = document.getElementById('emulsion-recipe-summary');

    expect(img.getAttribute('src')).toBe('/assets/emulsions/proof_agx.jpg');
    expect(img.alt).toBe('AgX proof');
    expect(stock?.textContent).toBe('AgX Neutral Capture');
    expect(summary?.textContent).toBe('AgX summary text');
  });

  it('switches active option, aria-pressed state, and readout on click', () => {
    const optAgx = document.getElementById('opt-agx') as HTMLButtonElement;
    const optChrome = document.getElementById(
      'opt-chrome',
    ) as HTMLButtonElement;
    const img = document.getElementById(
      'emulsion-showcase-img',
    ) as HTMLImageElement;
    const stock = document.getElementById('emulsion-recipe-stock');
    const processEl = document.getElementById('emulsion-recipe-process');

    optChrome.click();

    expect(optAgx.classList.contains('active')).toBe(false);
    expect(optAgx.getAttribute('aria-pressed')).toBe('false');
    expect(optChrome.classList.contains('active')).toBe(true);
    expect(optChrome.getAttribute('aria-pressed')).toBe('true');
    expect(img.getAttribute('src')).toBe(
      '/assets/emulsions/proof_chrome50.jpg',
    );
    expect(img.alt).toBe('Chrome 50 proof');
    expect(stock?.textContent).toBe('Ashigara Chrome 50');
    expect(processEl?.textContent).toBe('E-6 Reversal Slide');
  });

  it('supports ArrowDown, ArrowUp, Home, and End keyboard navigation', () => {
    const optAgx = document.getElementById('opt-agx') as HTMLButtonElement;
    const optChrome = document.getElementById(
      'opt-chrome',
    ) as HTMLButtonElement;
    const optBaryta = document.getElementById(
      'opt-baryta',
    ) as HTMLButtonElement;
    const stock = document.getElementById('emulsion-recipe-stock');

    optAgx.focus();
    optAgx.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'ArrowDown', cancelable: true }),
    );
    expect(document.activeElement).toBe(optChrome);
    expect(stock?.textContent).toBe('Ashigara Chrome 50');

    optChrome.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'End', cancelable: true }),
    );
    expect(document.activeElement).toBe(optBaryta);
    expect(stock?.textContent).toBe('Mobberley 400 + Baryta Paper');

    optBaryta.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'Home', cancelable: true }),
    );
    expect(document.activeElement).toBe(optAgx);
    expect(stock?.textContent).toBe('AgX Neutral Capture');

    optAgx.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'ArrowUp', cancelable: true }),
    );
    expect(document.activeElement).toBe(optBaryta);
    expect(stock?.textContent).toBe('Mobberley 400 + Baryta Paper');
  });

  it('removes listeners cleanly on unbind()', () => {
    const optChrome = document.getElementById(
      'opt-chrome',
    ) as HTMLButtonElement;
    const stock = document.getElementById('emulsion-recipe-stock');

    controller.unbind();
    optChrome.click();

    expect(stock?.textContent).toBe('AgX Neutral Capture');
  });
});
