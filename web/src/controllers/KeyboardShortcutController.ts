/**
 * KeyboardShortcutController
 *
 * Implements professional single-key desktop muscle memory with strict
 * first-responder shielding against active text fields, dropdown selects,
 * and open modals, conforming to First Proof Desktop Keyboard Architecture invariants.
 *
 * - ArrowUp / ArrowDown are reserved for focused controls (<select> options, range sliders).
 * - ArrowLeft / ArrowRight step between filmstrip photos (or cycle tabs inside a tablist).
 * - Single-key shortcuts (1..5, P/X/U, C, Z, [/], \) never fire inside text fields,
 *   dropdown <select>s, or open <dialog> modals.
 */

export interface KeyboardActions {
  onEscape: () => void;
  onSelectTab: (tab: string) => void;
  onResetAllEdits: () => void;
  onApplyAutoTone: () => void;
  onOpenExportModal: () => void;
  onToggleMetadata: () => void;
  onToggleLibraryDrawer?: () => void;
  onSetViewMode?: (mode: 'loupe' | 'grid') => void;
  isGridMode?: () => boolean;
  onGridNavigate?: (
    direction: 'left' | 'right' | 'up' | 'down',
    extend: boolean,
  ) => void;
  onSelectAll?: () => void;
  onSetRating: (rating: number) => void;
  onTogglePick: () => void;
  onToggleReject: () => void;
  onUnflag: () => void;
  onEnter: () => void;
  onToggleCrop: () => void;
  onCropFlipOrientation?: () => void;
  onTogglePixelPeep: () => void;
  onRotate: (deltaDeg: number) => void;
  onToggleEyedropper: (mode: 'wb') => void;
  onPeekOriginal: (active: boolean) => void;
  onNavigate: (direction: -1 | 1) => void;
  onToggleClippingOverlay?: () => void;
  onToggleHistogram?: () => void;
  isCropActive: () => boolean;
}

export function isTextInputActive(): boolean {
  const activeEl = document.activeElement;
  if (!activeEl) return false;
  const isInput =
    activeEl.tagName === 'INPUT' &&
    (activeEl as HTMLInputElement).type !== 'range';
  const isText =
    activeEl.tagName === 'TEXTAREA' ||
    (activeEl as HTMLElement).isContentEditable;
  return Boolean(isInput || isText);
}

export function isSelectActive(): boolean {
  return document.activeElement?.tagName === 'SELECT';
}

export function isDialogOpen(): boolean {
  return document.querySelector('dialog[open]') !== null;
}

export function isEditorialViewVisible(): boolean {
  const editorialView = document.getElementById('view-editorial');
  return Boolean(editorialView && !editorialView.classList.contains('hidden'));
}

export function isInteractiveControlFocused(): boolean {
  const activeEl = document.activeElement;
  if (!activeEl) return false;
  const tag = activeEl.tagName;
  if (
    tag === 'BUTTON' ||
    tag === 'SELECT' ||
    tag === 'SUMMARY' ||
    tag === 'A'
  ) {
    return true;
  }
  const role = activeEl.getAttribute('role');
  return role === 'button' || role === 'menuitem';
}

export class KeyboardShortcutController {
  private actions: KeyboardActions;
  private isBound: boolean = false;
  private keydownHandler: (e: KeyboardEvent) => void;
  private keyupHandler: (e: KeyboardEvent) => void;
  private blurHandler: () => void;

  constructor(actions: KeyboardActions) {
    this.actions = actions;

    this.keydownHandler = (e: KeyboardEvent) => this.handleKeyDown(e);
    this.keyupHandler = (e: KeyboardEvent) => this.handleKeyUp(e);
    this.blurHandler = () => this.handleBlur();
  }

  public bind(): void {
    if (this.isBound) return;
    window.addEventListener('keydown', this.keydownHandler);
    window.addEventListener('keyup', this.keyupHandler);
    window.addEventListener('blur', this.blurHandler);
    this.isBound = true;
  }

  public unbind(): void {
    if (!this.isBound) return;
    window.removeEventListener('keydown', this.keydownHandler);
    window.removeEventListener('keyup', this.keyupHandler);
    window.removeEventListener('blur', this.blurHandler);
    this.isBound = false;
  }

  private handleTablistArrow(e: KeyboardEvent): boolean {
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return false;
    const activeEl = document.activeElement as HTMLElement | null;
    const tablist = activeEl?.closest('[role="tablist"]');
    if (!tablist) return false;

    const tabs = Array.from(
      tablist.querySelectorAll<HTMLElement>('[role="tab"]'),
    );
    if (tabs.length === 0) return false;

    const currentIndex = activeEl ? tabs.indexOf(activeEl) : -1;
    if (currentIndex < 0) return false;

    const delta = e.key === 'ArrowRight' ? 1 : -1;
    const nextIndex = (currentIndex + delta + tabs.length) % tabs.length;
    const nextTab = tabs[nextIndex];
    const nextTabName = nextTab.getAttribute('data-tab');

    e.preventDefault();
    if (nextTabName) {
      this.actions.onSelectTab(nextTabName);
    }
    nextTab.focus();
    return true;
  }

  private handleKeyDown(e: KeyboardEvent): void {
    if (isEditorialViewVisible()) {
      return;
    }

    // 1. Escape key handling (defer to open <dialog>; otherwise dismiss/rollback/blur)
    if (e.key === 'Escape') {
      if (isDialogOpen()) return;
      this.actions.onEscape();
      return;
    }

    // 2. Strict Modal & First-Responder Shielding
    if (isDialogOpen() || isTextInputActive()) {
      return;
    }

    // 3. Tablist Arrow Navigation (roving focus within [role="tablist"])
    if (this.handleTablistArrow(e)) {
      return;
    }

    // 4. Modifier-based shortcuts
    if ((e.metaKey || e.ctrlKey) && !e.shiftKey) {
      if (e.key === '1') {
        e.preventDefault();
        this.actions.onSelectTab('develop');
        return;
      }
      if (e.key === '2') {
        e.preventDefault();
        this.actions.onSelectTab('emulsion');
        return;
      }
      if (e.key === '3') {
        e.preventDefault();
        this.actions.onSelectTab('detail');
        return;
      }
      if (e.key === '4') {
        e.preventDefault();
        this.actions.onSelectTab('optics');
        return;
      }
      if (e.key === 'e' || e.key === 'E') {
        e.preventDefault();
        this.actions.onOpenExportModal();
        return;
      }
      if ((e.key === 'u' || e.key === 'U') && !e.shiftKey) {
        e.preventDefault();
        this.actions.onApplyAutoTone();
        return;
      }
      if ((e.key === 'a' || e.key === 'A') && this.actions.isGridMode?.()) {
        e.preventDefault();
        this.actions.onSelectAll?.();
        return;
      }
    }

    if (
      (e.metaKey || e.ctrlKey) &&
      e.shiftKey &&
      (e.key === 'r' || e.key === 'R')
    ) {
      e.preventDefault();
      this.actions.onResetAllEdits();
      return;
    }

    // 5. Contact Sheet Grid & Filmstrip Arrow Navigation
    const activeRangeInput =
      document.activeElement?.tagName === 'INPUT' &&
      (document.activeElement as HTMLInputElement).type === 'range';
    if (this.actions.isGridMode?.() && !isSelectActive() && !activeRangeInput) {
      if (e.key === 'ArrowLeft') {
        e.preventDefault();
        this.actions.onGridNavigate?.('left', e.shiftKey);
        return;
      }
      if (e.key === 'ArrowRight') {
        e.preventDefault();
        this.actions.onGridNavigate?.('right', e.shiftKey);
        return;
      }
      if (e.key === 'ArrowUp') {
        e.preventDefault();
        this.actions.onGridNavigate?.('up', e.shiftKey);
        return;
      }
      if (e.key === 'ArrowDown') {
        e.preventDefault();
        this.actions.onGridNavigate?.('down', e.shiftKey);
        return;
      }
    }

    if (e.key === 'ArrowLeft') {
      e.preventDefault();
      this.actions.onNavigate(-1);
      return;
    }
    if (e.key === 'ArrowRight') {
      e.preventDefault();
      this.actions.onNavigate(1);
      return;
    }

    // Preserve native <select> type-ahead search and Enter confirmation
    if (isSelectActive()) {
      return;
    }

    const hasModifiers = e.metaKey || e.ctrlKey || e.altKey;

    // 6. Single-key muscle memory
    switch (e.key) {
      case 'g':
      case 'G':
        if (!hasModifiers) {
          this.actions.onSetViewMode?.('grid');
        }
        break;
      case 'e':
      case 'E':
        if (!hasModifiers) {
          this.actions.onSetViewMode?.('loupe');
        }
        break;
      case 'l':
      case 'L':
        if (!hasModifiers) {
          this.actions.onToggleLibraryDrawer?.();
        }
        break;
      case '1':
      case '2':
      case '3':
      case '4':
      case '5':
        this.actions.onSetRating(parseInt(e.key, 10));
        break;
      case '0':
        this.actions.onSetRating(0);
        break;
      case 'p':
      case 'P':
        this.actions.onTogglePick();
        break;
      case 'x':
      case 'X':
        if (this.actions.isCropActive() && this.actions.onCropFlipOrientation) {
          this.actions.onCropFlipOrientation();
          return;
        }
        this.actions.onToggleReject();
        break;
      case 'u':
      case 'U':
        this.actions.onUnflag();
        break;
      case 'Enter':
        if (!isInteractiveControlFocused()) {
          this.actions.onEnter();
        }
        break;
      case 'c':
      case 'C':
        this.actions.onToggleCrop();
        break;
      case 'z':
      case 'Z':
        if (!this.actions.isCropActive()) {
          this.actions.onTogglePixelPeep();
        }
        break;
      case 'i':
      case 'I':
        this.actions.onToggleMetadata();
        break;
      case 'j':
      case 'J':
        if (this.actions.onToggleClippingOverlay) {
          this.actions.onToggleClippingOverlay();
        }
        break;
      case 'h':
      case 'H':
        if (this.actions.onToggleHistogram) {
          this.actions.onToggleHistogram();
        }
        break;
      case '[':
        this.actions.onRotate(-90);
        break;
      case ']':
        this.actions.onRotate(90);
        break;
      case 'w':
      case 'W':
        this.actions.onToggleEyedropper('wb');
        break;
      case '\\':
        this.actions.onPeekOriginal(true);
        break;
    }
  }

  private handleKeyUp(e: KeyboardEvent): void {
    if (isEditorialViewVisible()) {
      return;
    }
    if (
      e.key === '\\' &&
      !isDialogOpen() &&
      !isTextInputActive() &&
      !isSelectActive()
    ) {
      this.actions.onPeekOriginal(false);
    }
  }

  private handleBlur(): void {
    this.actions.onPeekOriginal(false);
  }
}
