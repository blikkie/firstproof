/**
 * Interactive proof-sheet switcher for the overview page's Emulsion & Print
 * Chemistry showcase. Updates the active proof frame and chemistry readout
 * from declarative `data-proof-*` attributes on `.emulsion-proof-option` cards.
 */
export class EmulsionShowcaseController {
  private options: HTMLButtonElement[] = [];
  private imgEl: HTMLImageElement | null = null;
  private stockEl: HTMLElement | null = null;
  private processEl: HTMLElement | null = null;
  private summaryEl: HTMLElement | null = null;
  private unbindFns: Array<() => void> = [];

  constructor() {
    this.init();
  }

  public init(): void {
    const listEl = document.getElementById('emulsion-proof-list');
    this.imgEl = document.getElementById(
      'emulsion-showcase-img',
    ) as HTMLImageElement | null;
    this.stockEl = document.getElementById('emulsion-recipe-stock');
    this.processEl = document.getElementById('emulsion-recipe-process');
    this.summaryEl = document.getElementById('emulsion-recipe-summary');

    if (!listEl || !this.imgEl) return;

    this.options = Array.from(
      listEl.querySelectorAll<HTMLButtonElement>('.emulsion-proof-option'),
    );
    if (this.options.length === 0) return;

    const initialOption =
      this.options.find((btn) => btn.classList.contains('active')) ||
      this.options[0];
    this.selectOption(initialOption);

    this.options.forEach((btn, idx) => {
      const src = btn.getAttribute('data-proof-src');
      if (src && btn !== initialOption && typeof Image !== 'undefined') {
        const preload = new Image();
        preload.src = src;
      }

      const onClick = () => this.selectOption(btn);
      const onKeyDown = (e: KeyboardEvent) => this.handleOptionKeyDown(e, idx);
      btn.addEventListener('click', onClick);
      btn.addEventListener('keydown', onKeyDown);
      this.unbindFns.push(() => {
        btn.removeEventListener('click', onClick);
        btn.removeEventListener('keydown', onKeyDown);
      });
    });
  }

  private handleOptionKeyDown(e: KeyboardEvent, currentIdx: number): void {
    const count = this.options.length;
    if (count === 0) return;

    let nextIdx: number | null = null;
    if (e.key === 'ArrowDown' || e.key === 'ArrowRight') {
      nextIdx = (currentIdx + 1) % count;
    } else if (e.key === 'ArrowUp' || e.key === 'ArrowLeft') {
      nextIdx = (currentIdx - 1 + count) % count;
    } else if (e.key === 'Home') {
      nextIdx = 0;
    } else if (e.key === 'End') {
      nextIdx = count - 1;
    }

    if (nextIdx === null) return;
    e.preventDefault();
    const target = this.options[nextIdx];
    this.selectOption(target);
    target.focus();
  }

  public selectOption(option: HTMLButtonElement): void {
    for (const btn of this.options) {
      const isSelected = btn === option;
      btn.classList.toggle('active', isSelected);
      btn.setAttribute('aria-pressed', isSelected ? 'true' : 'false');
    }

    const src = option.getAttribute('data-proof-src');
    const alt = option.getAttribute('data-proof-alt');
    if (this.imgEl && src) {
      this.imgEl.src = src;
      if (alt !== null) {
        this.imgEl.alt = alt;
      }
    }

    const stock = option.getAttribute('data-proof-stock');
    const process = option.getAttribute('data-proof-process');
    const summary = option.getAttribute('data-proof-summary');

    if (this.stockEl && stock !== null) {
      this.stockEl.textContent = stock;
    }
    if (this.processEl && process !== null) {
      this.processEl.textContent = process;
    }
    if (this.summaryEl && summary !== null) {
      this.summaryEl.textContent = summary;
    }
  }

  public unbind(): void {
    for (const fn of this.unbindFns) {
      fn();
    }
    this.unbindFns = [];
    this.options = [];
  }
}
