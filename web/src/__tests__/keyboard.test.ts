import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  isTextInputActive,
  type KeyboardActions,
  KeyboardShortcutController,
} from '../controllers/KeyboardShortcutController';

describe('KeyboardShortcutController', () => {
  let actions: KeyboardActions;
  let controller: KeyboardShortcutController;

  beforeEach(() => {
    document.body.innerHTML = '';
    actions = {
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
      onToggleClippingOverlay: vi.fn(),
      onToggleHistogram: vi.fn(),
      isCropActive: vi.fn().mockReturnValue(false),
    };

    controller = new KeyboardShortcutController(actions);
    controller.bind();
  });

  afterEach(() => {
    controller.unbind();
    document.body.innerHTML = '';
    vi.restoreAllMocks();
  });

  describe('Single-Key Darkroom Shortcuts', () => {
    it('sets rating with keys 1 to 5 and clears with 0', () => {
      for (let r = 1; r <= 5; r++) {
        window.dispatchEvent(new KeyboardEvent('keydown', { key: String(r) }));
        expect(actions.onSetRating).toHaveBeenCalledWith(r);
      }
      window.dispatchEvent(new KeyboardEvent('keydown', { key: '0' }));
      expect(actions.onSetRating).toHaveBeenCalledWith(0);
    });

    it('sets pick, reject, and unflag status with P, X, U', () => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'p' }));
      expect(actions.onTogglePick).toHaveBeenCalledTimes(1);

      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'x' }));
      expect(actions.onToggleReject).toHaveBeenCalledTimes(1);

      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'u' }));
      expect(actions.onUnflag).toHaveBeenCalledTimes(1);
    });

    it('toggles crop mode with C and zoom with Z', () => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'c' }));
      expect(actions.onToggleCrop).toHaveBeenCalledTimes(1);

      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'z' }));
      expect(actions.onTogglePixelPeep).toHaveBeenCalledTimes(1);
    });

    it('toggles clipping overlay with J', () => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'j' }));
      expect(actions.onToggleClippingOverlay).toHaveBeenCalledTimes(1);

      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'J' }));
      expect(actions.onToggleClippingOverlay).toHaveBeenCalledTimes(2);
    });

    it('toggles histogram with H', () => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'h' }));
      expect(actions.onToggleHistogram).toHaveBeenCalledTimes(1);

      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'H' }));
      expect(actions.onToggleHistogram).toHaveBeenCalledTimes(2);
    });

    it('rotates canvas with [ and ]', () => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: '[' }));
      expect(actions.onRotate).toHaveBeenCalledWith(-90);

      window.dispatchEvent(new KeyboardEvent('keydown', { key: ']' }));
      expect(actions.onRotate).toHaveBeenCalledWith(90);
    });

    it('triggers original peek comparison with backslash on keydown and keyup', () => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: '\\' }));
      expect(actions.onPeekOriginal).toHaveBeenCalledWith(true);

      window.dispatchEvent(new KeyboardEvent('keyup', { key: '\\' }));
      expect(actions.onPeekOriginal).toHaveBeenCalledWith(false);
    });

    it('navigates photos with ArrowLeft and ArrowRight and leaves ArrowUp/ArrowDown for controls', () => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft' }));
      expect(actions.onNavigate).toHaveBeenCalledWith(-1);

      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight' }));
      expect(actions.onNavigate).toHaveBeenCalledWith(1);

      const upEvt = new KeyboardEvent('keydown', {
        key: 'ArrowUp',
        cancelable: true,
      });
      const downEvt = new KeyboardEvent('keydown', {
        key: 'ArrowDown',
        cancelable: true,
      });
      window.dispatchEvent(upEvt);
      window.dispatchEvent(downEvt);
      expect(upEvt.defaultPrevented).toBe(false);
      expect(downEvt.defaultPrevented).toBe(false);
      expect(actions.onNavigate).toHaveBeenCalledTimes(2);
    });
  });

  describe('Desktop Keyboard Architecture & First-Responder Shielding', () => {
    it('strictly suppresses all shortcuts when typing in a text input', () => {
      const input = document.createElement('input');
      input.type = 'text';
      document.body.appendChild(input);
      input.focus();

      expect(isTextInputActive()).toBe(true);

      // Try firing single-key shortcuts
      window.dispatchEvent(new KeyboardEvent('keydown', { key: '1' }));
      window.dispatchEvent(new KeyboardEvent('keydown', { key: '5' }));
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'p' }));
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'x' }));
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'c' }));
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'z' }));
      window.dispatchEvent(new KeyboardEvent('keydown', { key: '[' }));
      window.dispatchEvent(new KeyboardEvent('keydown', { key: ']' }));
      window.dispatchEvent(new KeyboardEvent('keydown', { key: '\\' }));
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft' }));

      // Invariant: ZERO darkroom mutations while typing
      expect(actions.onSetRating).not.toHaveBeenCalled();
      expect(actions.onTogglePick).not.toHaveBeenCalled();
      expect(actions.onToggleReject).not.toHaveBeenCalled();
      expect(actions.onToggleCrop).not.toHaveBeenCalled();
      expect(actions.onTogglePixelPeep).not.toHaveBeenCalled();
      expect(actions.onRotate).not.toHaveBeenCalled();
      expect(actions.onPeekOriginal).not.toHaveBeenCalled();
      expect(actions.onNavigate).not.toHaveBeenCalled();
    });

    it('strictly suppresses shortcuts when typing in a textarea or contenteditable element', () => {
      const textarea = document.createElement('textarea');
      document.body.appendChild(textarea);
      textarea.focus();

      expect(isTextInputActive()).toBe(true);

      window.dispatchEvent(new KeyboardEvent('keydown', { key: '3' }));
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'p' }));

      expect(actions.onSetRating).not.toHaveBeenCalled();
      expect(actions.onTogglePick).not.toHaveBeenCalled();
    });

    it('always executes Escape even when a text field is focused', () => {
      const input = document.createElement('input');
      document.body.appendChild(input);
      input.focus();

      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
      expect(actions.onEscape).toHaveBeenCalledTimes(1);
    });

    it('resumes shortcuts once the text field is blurred', () => {
      const input = document.createElement('input');
      document.body.appendChild(input);
      input.focus();
      input.blur();

      expect(isTextInputActive()).toBe(false);

      window.dispatchEvent(new KeyboardEvent('keydown', { key: '4' }));
      expect(actions.onSetRating).toHaveBeenCalledWith(4);
    });
  });

  describe('Modifier-Based Shortcuts', () => {
    it('switches tabs with Cmd/Ctrl + 1..4', () => {
      const tabs = ['develop', 'emulsion', 'detail', 'optics'];
      tabs.forEach((tab, idx) => {
        window.dispatchEvent(
          new KeyboardEvent('keydown', {
            key: String(idx + 1),
            metaKey: true,
          }),
        );
        expect(actions.onSelectTab).toHaveBeenCalledWith(tab);
      });
    });

    it('toggles metadata with single key I', () => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'i' }));
      expect(actions.onToggleMetadata).toHaveBeenCalledTimes(1);

      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'I' }));
      expect(actions.onToggleMetadata).toHaveBeenCalledTimes(2);
    });

    it('opens export modal with Cmd/Ctrl + E', () => {
      window.dispatchEvent(
        new KeyboardEvent('keydown', { key: 'e', metaKey: true }),
      );
      expect(actions.onOpenExportModal).toHaveBeenCalledTimes(1);
    });

    it('resets edits with Cmd/Ctrl + Shift + R', () => {
      window.dispatchEvent(
        new KeyboardEvent('keydown', {
          key: 'r',
          metaKey: true,
          shiftKey: true,
        }),
      );
      expect(actions.onResetAllEdits).toHaveBeenCalledTimes(1);
    });
  });

  describe('Control-Aware Arrow Keys, Modals, and Tablist Interaction', () => {
    it('shields single-key shortcuts on focused <select> while allowing ArrowLeft/ArrowRight navigation and keeping ArrowUp/ArrowDown native', () => {
      const select = document.createElement('select');
      const opt1 = document.createElement('option');
      opt1.value = 'None';
      opt1.text = 'None';
      const opt2 = document.createElement('option');
      opt2.value = 'RochesterPortrait400';
      opt2.text = 'Rochester Portrait 400';
      select.append(opt1, opt2);
      document.body.appendChild(select);
      select.focus();

      window.dispatchEvent(new KeyboardEvent('keydown', { key: '1' }));
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'p' }));
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'x' }));
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'c' }));
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'z' }));
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter' }));
      expect(actions.onSetRating).not.toHaveBeenCalled();
      expect(actions.onTogglePick).not.toHaveBeenCalled();
      expect(actions.onToggleReject).not.toHaveBeenCalled();
      expect(actions.onToggleCrop).not.toHaveBeenCalled();
      expect(actions.onTogglePixelPeep).not.toHaveBeenCalled();
      expect(actions.onEnter).not.toHaveBeenCalled();

      const upEvt = new KeyboardEvent('keydown', {
        key: 'ArrowUp',
        cancelable: true,
      });
      const downEvt = new KeyboardEvent('keydown', {
        key: 'ArrowDown',
        cancelable: true,
      });
      window.dispatchEvent(upEvt);
      window.dispatchEvent(downEvt);
      expect(upEvt.defaultPrevented).toBe(false);
      expect(downEvt.defaultPrevented).toBe(false);
      expect(actions.onNavigate).not.toHaveBeenCalled();

      const leftEvt = new KeyboardEvent('keydown', {
        key: 'ArrowLeft',
        cancelable: true,
      });
      const rightEvt = new KeyboardEvent('keydown', {
        key: 'ArrowRight',
        cancelable: true,
      });
      window.dispatchEvent(leftEvt);
      window.dispatchEvent(rightEvt);
      expect(leftEvt.defaultPrevented).toBe(true);
      expect(rightEvt.defaultPrevented).toBe(true);
      expect(actions.onNavigate).toHaveBeenNthCalledWith(1, -1);
      expect(actions.onNavigate).toHaveBeenNthCalledWith(2, 1);
    });

    it('keeps ArrowUp/ArrowDown native on range sliders while supporting ArrowLeft/ArrowRight photo navigation and culling shortcuts', () => {
      const slider = document.createElement('input');
      slider.type = 'range';
      slider.min = '-3';
      slider.max = '3';
      slider.step = '0.05';
      slider.value = '0';
      document.body.appendChild(slider);
      slider.focus();

      const upEvt = new KeyboardEvent('keydown', {
        key: 'ArrowUp',
        cancelable: true,
      });
      const downEvt = new KeyboardEvent('keydown', {
        key: 'ArrowDown',
        cancelable: true,
      });
      window.dispatchEvent(upEvt);
      window.dispatchEvent(downEvt);
      expect(upEvt.defaultPrevented).toBe(false);
      expect(downEvt.defaultPrevented).toBe(false);
      expect(actions.onNavigate).not.toHaveBeenCalled();

      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight' }));
      expect(actions.onNavigate).toHaveBeenCalledWith(1);

      window.dispatchEvent(new KeyboardEvent('keydown', { key: '4' }));
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'p' }));
      expect(actions.onSetRating).toHaveBeenCalledWith(4);
      expect(actions.onTogglePick).toHaveBeenCalledTimes(1);
    });

    it('suppresses background shortcuts and Escape handler when a <dialog open> modal is open', () => {
      const dialog = document.createElement('dialog');
      dialog.setAttribute('open', '');
      document.body.appendChild(dialog);

      window.dispatchEvent(new KeyboardEvent('keydown', { key: '5' }));
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft' }));
      window.dispatchEvent(
        new KeyboardEvent('keydown', { key: 'e', metaKey: true }),
      );
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));

      expect(actions.onSetRating).not.toHaveBeenCalled();
      expect(actions.onNavigate).not.toHaveBeenCalled();
      expect(actions.onOpenExportModal).not.toHaveBeenCalled();
      expect(actions.onEscape).not.toHaveBeenCalled();
    });

    it('does not trigger onEnter when focus is on a button', () => {
      const button = document.createElement('button');
      button.type = 'button';
      document.body.appendChild(button);
      button.focus();

      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter' }));
      expect(actions.onEnter).not.toHaveBeenCalled();
    });

    it('cycles inspector tabs and moves focus with ArrowLeft/ArrowRight when a tab has focus', () => {
      document.body.innerHTML = `
        <div role="tablist">
          <button id="t1" role="tab" data-tab="develop">Develop</button>
          <button id="t2" role="tab" data-tab="emulsion">Emulsion</button>
          <button id="t3" role="tab" data-tab="detail">Detail</button>
        </div>
      `;
      const t1 = document.getElementById('t1') as HTMLButtonElement;
      const t2 = document.getElementById('t2') as HTMLButtonElement;
      const t3 = document.getElementById('t3') as HTMLButtonElement;

      t1.focus();
      const rightEvt = new KeyboardEvent('keydown', {
        key: 'ArrowRight',
        cancelable: true,
      });
      window.dispatchEvent(rightEvt);
      expect(rightEvt.defaultPrevented).toBe(true);
      expect(actions.onSelectTab).toHaveBeenCalledWith('emulsion');
      expect(document.activeElement).toBe(t2);
      expect(actions.onNavigate).not.toHaveBeenCalled();

      // Wrapping backward from first tab selects last tab
      t1.focus();
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft' }));
      expect(actions.onSelectTab).toHaveBeenCalledWith('detail');
      expect(document.activeElement).toBe(t3);
    });

    it('suppresses darkroom shortcuts while overview (#view-editorial) is visible', () => {
      document.body.innerHTML = `<div id="view-editorial"></div>`;

      window.dispatchEvent(new KeyboardEvent('keydown', { key: '5' }));
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft' }));
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'c' }));
      window.dispatchEvent(new KeyboardEvent('keydown', { key: '\\' }));
      window.dispatchEvent(new KeyboardEvent('keyup', { key: '\\' }));

      expect(actions.onSetRating).not.toHaveBeenCalled();
      expect(actions.onNavigate).not.toHaveBeenCalled();
      expect(actions.onToggleCrop).not.toHaveBeenCalled();
      expect(actions.onPeekOriginal).not.toHaveBeenCalled();

      // Resumes when #view-editorial is hidden
      document.getElementById('view-editorial')?.classList.add('hidden');
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight' }));
      expect(actions.onNavigate).toHaveBeenCalledWith(1);
    });
  });
});
