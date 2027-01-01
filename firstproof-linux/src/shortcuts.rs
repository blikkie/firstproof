use firstproof_app_core::{
    resolve_shortcut_action, ShortcutAction, ShortcutAppMode, ShortcutFocusContext,
    ShortcutKeyInput,
};
use gtk4::gdk;
use gtk4::prelude::*;

/// Inspects the focused widget ancestry inside `window` to populate OS focus flags.
pub fn inspect_focus_context(window: &impl IsA<gtk4::Window>) -> ShortcutFocusContext {
    let mut ctx = ShortcutFocusContext::default();
    let Some(mut widget) = RootExt::focus(window.as_ref()) else {
        return ctx;
    };
    loop {
        if widget.is::<gtk4::Editable>()
            || widget.is::<gtk4::TextView>()
            || widget.is::<gtk4::SearchEntry>()
        {
            ctx.text_input = true;
        }
        if widget.is::<gtk4::Popover>() {
            ctx.popover_open = true;
        }
        if widget.is::<gtk4::Button>()
            || widget.is::<gtk4::ToggleButton>()
            || widget.is::<gtk4::MenuButton>()
            || widget.is::<libadwaita::SplitButton>()
            || widget.is::<gtk4::CheckButton>()
            || widget.is::<gtk4::Switch>()
            || widget.is::<gtk4::DropDown>()
            || widget.is::<gtk4::ListBoxRow>()
        {
            ctx.interactive_control = true;
        }
        let Some(parent) = widget.parent() else {
            return ctx;
        };
        widget = parent;
    }
}

/// Checks whether keyboard focus is currently inside a text input widget so single-key
/// darkroom shortcuts never hijack typing inside SearchEntry or Album name fields.
pub fn is_text_input_focused(window: &impl IsA<gtk4::Window>) -> bool {
    inspect_focus_context(window).text_input
}

fn gdk_key_to_canonical(key: gdk::Key) -> Option<&'static str> {
    Some(match key {
        gdk::Key::_0 | gdk::Key::KP_0 => "0",
        gdk::Key::_1 => "1",
        gdk::Key::_2 => "2",
        gdk::Key::_3 => "3",
        gdk::Key::_4 => "4",
        gdk::Key::_5 => "5",
        gdk::Key::a | gdk::Key::A => "a",
        gdk::Key::c | gdk::Key::C => "c",
        gdk::Key::d | gdk::Key::D => "d",
        gdk::Key::e | gdk::Key::E => "e",
        gdk::Key::g | gdk::Key::G => "g",
        gdk::Key::h | gdk::Key::H => "h",
        gdk::Key::i | gdk::Key::I => "i",
        gdk::Key::j | gdk::Key::J => "j",
        gdk::Key::l | gdk::Key::L => "l",
        gdk::Key::o | gdk::Key::O => "o",
        gdk::Key::p | gdk::Key::P => "p",
        gdk::Key::r | gdk::Key::R => "r",
        gdk::Key::u | gdk::Key::U => "u",
        gdk::Key::v | gdk::Key::V => "v",
        gdk::Key::x | gdk::Key::X => "x",
        gdk::Key::y | gdk::Key::Y => "y",
        gdk::Key::z | gdk::Key::Z => "z",
        gdk::Key::comma => ",",
        gdk::Key::equal | gdk::Key::plus | gdk::Key::KP_Add => "=",
        gdk::Key::minus | gdk::Key::KP_Subtract => "-",
        gdk::Key::bracketleft => "[",
        gdk::Key::bracketright => "]",
        gdk::Key::backslash => "\\",
        gdk::Key::Return | gdk::Key::KP_Enter => "return",
        gdk::Key::Escape => "escape",
        gdk::Key::space => "space",
        gdk::Key::F11 => "f11",
        gdk::Key::Left => "left",
        gdk::Key::Right => "right",
        gdk::Key::Up => "up",
        gdk::Key::Down => "down",
        _ => return None,
    })
}

/// Maps a GDK key event cleanly to a shared `ShortcutAction` via `firstproof-app-core`.
pub fn classify_shortcut_with_context(
    key: gdk::Key,
    mods: gdk::ModifierType,
    focus: ShortcutFocusContext,
    mode: ShortcutAppMode,
) -> Option<ShortcutAction> {
    let key_name = gdk_key_to_canonical(key)?;
    resolve_shortcut_action(
        ShortcutKeyInput {
            key: key_name.to_string(),
            primary_mod: mods.contains(gdk::ModifierType::CONTROL_MASK),
            shift: mods.contains(gdk::ModifierType::SHIFT_MASK),
            alt: mods.contains(gdk::ModifierType::ALT_MASK),
            super_mod: mods.contains(gdk::ModifierType::SUPER_MASK),
        },
        focus,
        mode,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use firstproof_app_core::ShortcutStatus;

    #[test]
    fn gdk_adapter_delegates_shielding_and_escape_precedence() {
        let none = gdk::ModifierType::empty();
        let ctrl = gdk::ModifierType::CONTROL_MASK;
        let ctrl_shift = ctrl | gdk::ModifierType::SHIFT_MASK;
        let text = ShortcutFocusContext {
            text_input: true,
            ..Default::default()
        };
        let pop = ShortcutFocusContext {
            popover_open: true,
            ..Default::default()
        };
        let btn = ShortcutFocusContext {
            interactive_control: true,
            ..Default::default()
        };

        assert_eq!(
            classify_shortcut_with_context(gdk::Key::_1, none, text, ShortcutAppMode::Detail),
            None
        );
        assert_eq!(
            classify_shortcut_with_context(gdk::Key::z, ctrl, text, ShortcutAppMode::Detail),
            None
        );
        assert_eq!(
            classify_shortcut_with_context(gdk::Key::o, ctrl, text, ShortcutAppMode::Detail),
            Some(ShortcutAction::OpenPhoto)
        );
        assert_eq!(
            classify_shortcut_with_context(gdk::Key::Escape, none, text, ShortcutAppMode::Detail),
            Some(ShortcutAction::BlurTextInput)
        );
        assert_eq!(
            classify_shortcut_with_context(gdk::Key::Escape, none, pop, ShortcutAppMode::Detail),
            None
        );
        assert_eq!(
            classify_shortcut_with_context(gdk::Key::F11, none, pop, ShortcutAppMode::Grid),
            None
        );
        assert_eq!(
            classify_shortcut_with_context(gdk::Key::comma, ctrl, pop, ShortcutAppMode::Grid),
            None
        );
        assert_eq!(
            classify_shortcut_with_context(gdk::Key::Return, none, btn, ShortcutAppMode::Grid),
            None
        );
        assert_eq!(
            classify_shortcut_with_context(gdk::Key::space, none, btn, ShortcutAppMode::Grid),
            None
        );
        assert_eq!(
            classify_shortcut_with_context(
                gdk::Key::p,
                none,
                Default::default(),
                ShortcutAppMode::Grid
            ),
            Some(ShortcutAction::SetStatus {
                status: ShortcutStatus::Pick
            })
        );
        assert_eq!(
            classify_shortcut_with_context(
                gdk::Key::KP_Add,
                ctrl,
                Default::default(),
                ShortcutAppMode::Detail
            ),
            Some(ShortcutAction::ZoomIn)
        );
        assert_eq!(
            classify_shortcut_with_context(
                gdk::Key::i,
                ctrl_shift,
                Default::default(),
                ShortcutAppMode::Grid
            ),
            Some(ShortcutAction::ImportFolder)
        );
        assert_eq!(
            classify_shortcut_with_context(
                gdk::Key::e,
                ctrl_shift,
                text,
                ShortcutAppMode::Grid
            ),
            None
        );
    }
}
