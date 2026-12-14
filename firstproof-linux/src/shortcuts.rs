use gtk4::gdk;
use gtk4::prelude::*;

/// Logical action mapped from a keyboard shortcut in the darkroom window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutAction {
    SetRating(i32),
    SetStatus(&'static str),
    ToggleCrop,
    ToggleZoom100,
    RotateCcw,
    RotateCw,
    ToggleOriginal,
    Undo,
    Redo,
    OpenPhoto,
    OpenFolder,
    CancelEscape,
    PrevPhoto,
    NextPhoto,
}

/// Checks whether keyboard focus is currently inside a text input widget so single-key
/// darkroom shortcuts (`1`..`5`, `P`/`X`/`U`, `C`, `Z`, `[`, `]`, `\`) never hijack typing.
pub fn is_text_input_focused(window: &impl IsA<gtk4::Window>) -> bool {
    let Some(focus_widget) = RootExt::focus(window.as_ref()) else {
        return false;
    };
    focus_widget.is::<gtk4::Editable>() || focus_widget.is::<gtk4::TextView>()
}

/// Maps a GDK key event cleanly to a `ShortcutAction`, shielding single-key shortcuts when typing.
pub fn classify_shortcut(
    key: gdk::Key,
    mods: gdk::ModifierType,
    text_input_focused: bool,
) -> Option<ShortcutAction> {
    let ctrl = mods.contains(gdk::ModifierType::CONTROL_MASK);
    let shift = mods.contains(gdk::ModifierType::SHIFT_MASK);
    let alt = mods.contains(gdk::ModifierType::ALT_MASK);

    if ctrl && !alt {
        return match key {
            gdk::Key::z | gdk::Key::Z if shift => Some(ShortcutAction::Redo),
            gdk::Key::z | gdk::Key::Z => Some(ShortcutAction::Undo),
            gdk::Key::y | gdk::Key::Y => Some(ShortcutAction::Redo),
            gdk::Key::o | gdk::Key::O if shift => Some(ShortcutAction::OpenFolder),
            gdk::Key::o | gdk::Key::O => Some(ShortcutAction::OpenPhoto),
            _ => None,
        };
    }

    if text_input_focused || alt || mods.contains(gdk::ModifierType::SUPER_MASK) {
        return None;
    }

    match key {
        gdk::Key::_0 => Some(ShortcutAction::SetRating(0)),
        gdk::Key::_1 => Some(ShortcutAction::SetRating(1)),
        gdk::Key::_2 => Some(ShortcutAction::SetRating(2)),
        gdk::Key::_3 => Some(ShortcutAction::SetRating(3)),
        gdk::Key::_4 => Some(ShortcutAction::SetRating(4)),
        gdk::Key::_5 => Some(ShortcutAction::SetRating(5)),
        gdk::Key::p | gdk::Key::P => Some(ShortcutAction::SetStatus("Pick")),
        gdk::Key::x | gdk::Key::X => Some(ShortcutAction::SetStatus("Reject")),
        gdk::Key::u | gdk::Key::U => Some(ShortcutAction::SetStatus("None")),
        gdk::Key::c | gdk::Key::C => Some(ShortcutAction::ToggleCrop),
        gdk::Key::z | gdk::Key::Z => Some(ShortcutAction::ToggleZoom100),
        gdk::Key::bracketleft => Some(ShortcutAction::RotateCcw),
        gdk::Key::bracketright => Some(ShortcutAction::RotateCw),
        gdk::Key::backslash => Some(ShortcutAction::ToggleOriginal),
        gdk::Key::Escape => Some(ShortcutAction::CancelEscape),
        gdk::Key::Left => Some(ShortcutAction::PrevPhoto),
        gdk::Key::Right => Some(ShortcutAction::NextPhoto),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shields_single_key_shortcuts_while_text_field_has_focus() {
        let none = gdk::ModifierType::empty();
        assert_eq!(classify_shortcut(gdk::Key::_1, none, true), None);
        assert_eq!(classify_shortcut(gdk::Key::p, none, true), None);
        assert_eq!(classify_shortcut(gdk::Key::c, none, true), None);
        assert_eq!(classify_shortcut(gdk::Key::backslash, none, true), None);
        assert_eq!(classify_shortcut(gdk::Key::bracketleft, none, true), None);

        // Ctrl+Z remains available even if a text widget had focus previously unless handled there.
        assert_eq!(
            classify_shortcut(gdk::Key::z, gdk::ModifierType::CONTROL_MASK, true),
            Some(ShortcutAction::Undo)
        );
    }

    #[test]
    fn maps_canonical_darkroom_shortcuts_when_canvas_focused() {
        let none = gdk::ModifierType::empty();
        assert_eq!(
            classify_shortcut(gdk::Key::_3, none, false),
            Some(ShortcutAction::SetRating(3))
        );
        assert_eq!(
            classify_shortcut(gdk::Key::p, none, false),
            Some(ShortcutAction::SetStatus("Pick"))
        );
        assert_eq!(
            classify_shortcut(gdk::Key::x, none, false),
            Some(ShortcutAction::SetStatus("Reject"))
        );
        assert_eq!(
            classify_shortcut(gdk::Key::u, none, false),
            Some(ShortcutAction::SetStatus("None"))
        );
        assert_eq!(
            classify_shortcut(gdk::Key::c, none, false),
            Some(ShortcutAction::ToggleCrop)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::z, none, false),
            Some(ShortcutAction::ToggleZoom100)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::bracketleft, none, false),
            Some(ShortcutAction::RotateCcw)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::bracketright, none, false),
            Some(ShortcutAction::RotateCw)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::backslash, none, false),
            Some(ShortcutAction::ToggleOriginal)
        );
        assert_eq!(
            classify_shortcut(
                gdk::Key::z,
                gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK,
                false
            ),
            Some(ShortcutAction::Redo)
        );
    }
}
