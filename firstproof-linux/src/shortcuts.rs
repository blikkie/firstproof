use gtk4::gdk;
use gtk4::prelude::*;

/// Logical action mapped from a keyboard shortcut in the darkroom window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutAction {
    SetRating(i32),
    SetStatus(&'static str),
    ToggleCrop,
    ToggleZoom100,
    ZoomFit,
    ZoomIn,
    ZoomOut,
    RotateCcw,
    RotateCw,
    ToggleOriginal,
    Undo,
    Redo,
    ResetAllEdits,
    AutoTone,
    CopyEdits,
    PasteEdits,
    SelectAll,
    DeselectAll,
    ToggleBulkSelect,
    OpenPhoto,
    OpenFolder,
    ImportFolder,
    OpenPreferences,
    ToggleFullscreen,
    ViewGrid,
    ViewDetail,
    ConfirmEnter,
    ToggleLibrarySidebar,
    ToggleHistogram,
    ToggleClippingOverlay,
    ToggleSoftProof,
    ToggleGamutWarning,
    Export,
    ExportPortable,
    Print,
    PrintPdf,
    CancelEscape,
    PrevPhoto,
    NextPhoto,
    MoveUp,
    MoveDown,
}

/// Keyboard focus context used to keep capture-phase shortcuts from hijacking text inputs,
/// open popovers, or focused interactive buttons/rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FocusContext {
    pub text_input: bool,
    pub popover_open: bool,
    pub interactive_control: bool,
}

/// Inspects the focused widget ancestry inside `window`.
pub fn inspect_focus_context(window: &impl IsA<gtk4::Window>) -> FocusContext {
    let mut ctx = FocusContext::default();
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
/// darkroom shortcuts (`1`..`5`, `P`/`X`/`U`, `C`, `Z`, `[`, `]`, `\`, `G`, `E`, `L`)
/// never hijack typing inside SearchEntry or Album name fields.
pub fn is_text_input_focused(window: &impl IsA<gtk4::Window>) -> bool {
    inspect_focus_context(window).text_input
}

/// Maps a GDK key event cleanly to a `ShortcutAction`, respecting text inputs, popovers, and buttons.
pub fn classify_shortcut(
    key: gdk::Key,
    mods: gdk::ModifierType,
    text_input_focused: bool,
) -> Option<ShortcutAction> {
    classify_shortcut_with_focus(
        key,
        mods,
        FocusContext {
            text_input: text_input_focused,
            ..Default::default()
        },
    )
}

/// Maps a GDK key event using full window `FocusContext`.
pub fn classify_shortcut_with_focus(
    key: gdk::Key,
    mods: gdk::ModifierType,
    focus: FocusContext,
) -> Option<ShortcutAction> {
    let ctrl = mods.contains(gdk::ModifierType::CONTROL_MASK);
    let shift = mods.contains(gdk::ModifierType::SHIFT_MASK);
    let alt = mods.contains(gdk::ModifierType::ALT_MASK);
    let super_mod = mods.contains(gdk::ModifierType::SUPER_MASK);

    if ctrl && !alt && !super_mod {
        return match key {
            gdk::Key::comma if !shift && !focus.popover_open => {
                Some(ShortcutAction::OpenPreferences)
            }
            gdk::Key::o | gdk::Key::O if shift => Some(ShortcutAction::OpenFolder),
            gdk::Key::o | gdk::Key::O => Some(ShortcutAction::OpenPhoto),
            gdk::Key::i | gdk::Key::I if shift && !focus.text_input && !focus.popover_open => {
                Some(ShortcutAction::ImportFolder)
            }
            gdk::Key::e | gdk::Key::E if shift && !focus.text_input && !focus.popover_open => {
                Some(ShortcutAction::ExportPortable)
            }
            gdk::Key::e | gdk::Key::E if !focus.text_input && !focus.popover_open => {
                Some(ShortcutAction::Export)
            }
            gdk::Key::p | gdk::Key::P if shift && !focus.text_input => {
                Some(ShortcutAction::PrintPdf)
            }
            gdk::Key::p | gdk::Key::P if !focus.text_input => Some(ShortcutAction::Print),
            _ if focus.text_input => None,
            gdk::Key::z | gdk::Key::Z if shift => Some(ShortcutAction::Redo),
            gdk::Key::z | gdk::Key::Z => Some(ShortcutAction::Undo),
            gdk::Key::r | gdk::Key::R if shift => Some(ShortcutAction::ResetAllEdits),
            gdk::Key::c | gdk::Key::C if shift => Some(ShortcutAction::CopyEdits),
            gdk::Key::v | gdk::Key::V if shift => Some(ShortcutAction::PasteEdits),
            gdk::Key::u | gdk::Key::U if !shift => Some(ShortcutAction::AutoTone),
            gdk::Key::y | gdk::Key::Y if shift => Some(ShortcutAction::ToggleGamutWarning),
            gdk::Key::y | gdk::Key::Y => Some(ShortcutAction::ToggleSoftProof),
            gdk::Key::a | gdk::Key::A => Some(ShortcutAction::SelectAll),
            gdk::Key::d | gdk::Key::D => Some(ShortcutAction::DeselectAll),
            gdk::Key::_0 | gdk::Key::KP_0 => Some(ShortcutAction::ZoomFit),
            gdk::Key::equal | gdk::Key::plus | gdk::Key::KP_Add => Some(ShortcutAction::ZoomIn),
            gdk::Key::minus | gdk::Key::KP_Subtract => Some(ShortcutAction::ZoomOut),
            gdk::Key::bracketleft => Some(ShortcutAction::RotateCcw),
            gdk::Key::bracketright => Some(ShortcutAction::RotateCw),
            _ => None,
        };
    }

    if !ctrl && !alt && !super_mod && !focus.popover_open && key == gdk::Key::F11 {
        return Some(ShortcutAction::ToggleFullscreen);
    }

    if !alt && !super_mod && key == gdk::Key::Escape {
        return (!focus.popover_open).then_some(ShortcutAction::CancelEscape);
    }

    if focus.text_input || focus.popover_open || alt || super_mod {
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
        gdk::Key::g | gdk::Key::G => Some(ShortcutAction::ViewGrid),
        gdk::Key::e | gdk::Key::E | gdk::Key::d | gdk::Key::D => Some(ShortcutAction::ViewDetail),
        gdk::Key::Return | gdk::Key::KP_Enter if !focus.interactive_control => {
            Some(ShortcutAction::ConfirmEnter)
        }
        gdk::Key::space if !focus.interactive_control => Some(ShortcutAction::ToggleBulkSelect),
        gdk::Key::l | gdk::Key::L => Some(ShortcutAction::ToggleLibrarySidebar),
        gdk::Key::h | gdk::Key::H => Some(ShortcutAction::ToggleHistogram),
        gdk::Key::j | gdk::Key::J => Some(ShortcutAction::ToggleClippingOverlay),
        gdk::Key::bracketleft => Some(ShortcutAction::RotateCcw),
        gdk::Key::bracketright => Some(ShortcutAction::RotateCw),
        gdk::Key::backslash => Some(ShortcutAction::ToggleOriginal),
        gdk::Key::Escape => Some(ShortcutAction::CancelEscape),
        gdk::Key::Left => Some(ShortcutAction::PrevPhoto),
        gdk::Key::Right => Some(ShortcutAction::NextPhoto),
        gdk::Key::Up => Some(ShortcutAction::MoveUp),
        gdk::Key::Down => Some(ShortcutAction::MoveDown),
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
        assert_eq!(classify_shortcut(gdk::Key::g, none, true), None);
        assert_eq!(classify_shortcut(gdk::Key::e, none, true), None);
        assert_eq!(classify_shortcut(gdk::Key::l, none, true), None);
        assert_eq!(classify_shortcut(gdk::Key::backslash, none, true), None);

        assert_eq!(
            classify_shortcut(gdk::Key::z, gdk::ModifierType::CONTROL_MASK, true),
            None
        );
        assert_eq!(
            classify_shortcut(
                gdk::Key::z,
                gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK,
                true
            ),
            None
        );
        assert_eq!(
            classify_shortcut(gdk::Key::y, gdk::ModifierType::CONTROL_MASK, true),
            None
        );
        assert_eq!(
            classify_shortcut(gdk::Key::a, gdk::ModifierType::CONTROL_MASK, true),
            None
        );
        assert_eq!(
            classify_shortcut(gdk::Key::o, gdk::ModifierType::CONTROL_MASK, true),
            Some(ShortcutAction::OpenPhoto)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::z, gdk::ModifierType::CONTROL_MASK, false),
            Some(ShortcutAction::Undo)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::a, gdk::ModifierType::CONTROL_MASK, false),
            Some(ShortcutAction::SelectAll)
        );
    }

    #[test]
    fn maps_canonical_darkroom_and_grid_shortcuts() {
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
            classify_shortcut(gdk::Key::g, none, false),
            Some(ShortcutAction::ViewGrid)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::e, none, false),
            Some(ShortcutAction::ViewDetail)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::d, none, false),
            Some(ShortcutAction::ViewDetail)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::d, gdk::ModifierType::CONTROL_MASK, false),
            Some(ShortcutAction::DeselectAll)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::_0, gdk::ModifierType::CONTROL_MASK, false),
            Some(ShortcutAction::ZoomFit)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::equal, gdk::ModifierType::CONTROL_MASK, false),
            Some(ShortcutAction::ZoomIn)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::minus, gdk::ModifierType::CONTROL_MASK, false),
            Some(ShortcutAction::ZoomOut)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::y, gdk::ModifierType::CONTROL_MASK, false),
            Some(ShortcutAction::ToggleSoftProof)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::l, none, false),
            Some(ShortcutAction::ToggleLibrarySidebar)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::Up, none, false),
            Some(ShortcutAction::MoveUp)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::Down, none, false),
            Some(ShortcutAction::MoveDown)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::h, none, false),
            Some(ShortcutAction::ToggleHistogram)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::j, none, false),
            Some(ShortcutAction::ToggleClippingOverlay)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::e, gdk::ModifierType::CONTROL_MASK, false),
            Some(ShortcutAction::Export)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::p, gdk::ModifierType::CONTROL_MASK, false),
            Some(ShortcutAction::Print)
        );
        assert_eq!(
            classify_shortcut(
                gdk::Key::p,
                gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK,
                false
            ),
            Some(ShortcutAction::PrintPdf)
        );
        assert_eq!(
            classify_shortcut(
                gdk::Key::p,
                gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK,
                true
            ),
            None
        );
        assert_eq!(
            classify_shortcut(gdk::Key::e, gdk::ModifierType::CONTROL_MASK, true),
            None
        );
        assert_eq!(
            classify_shortcut(gdk::Key::Return, none, false),
            Some(ShortcutAction::ConfirmEnter)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::space, none, false),
            Some(ShortcutAction::ToggleBulkSelect)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::space, none, true),
            None
        );
        assert_eq!(
            classify_shortcut(gdk::Key::Escape, none, false),
            Some(ShortcutAction::CancelEscape)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::Escape, none, true),
            Some(ShortcutAction::CancelEscape)
        );
        assert_eq!(
            classify_shortcut(
                gdk::Key::r,
                gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK,
                false
            ),
            Some(ShortcutAction::ResetAllEdits)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::u, gdk::ModifierType::CONTROL_MASK, false),
            Some(ShortcutAction::AutoTone)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::u, gdk::ModifierType::CONTROL_MASK, true),
            None
        );
        assert_eq!(
            classify_shortcut(
                gdk::Key::c,
                gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK,
                false
            ),
            Some(ShortcutAction::CopyEdits)
        );
        assert_eq!(
            classify_shortcut(
                gdk::Key::v,
                gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK,
                false
            ),
            Some(ShortcutAction::PasteEdits)
        );
        assert_eq!(
            classify_shortcut(
                gdk::Key::c,
                gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK,
                true
            ),
            None
        );
        assert_eq!(
            classify_shortcut(gdk::Key::y, gdk::ModifierType::CONTROL_MASK, false),
            Some(ShortcutAction::ToggleSoftProof)
        );
        assert_eq!(
            classify_shortcut(
                gdk::Key::y,
                gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK,
                false
            ),
            Some(ShortcutAction::ToggleGamutWarning)
        );
        // Focused buttons/sidebar rows keep Return; open popovers keep Escape & single keys.
        let button_focus = FocusContext {
            interactive_control: true,
            ..Default::default()
        };
        assert_eq!(
            classify_shortcut_with_focus(gdk::Key::Return, none, button_focus),
            None
        );
        assert_eq!(
            classify_shortcut_with_focus(gdk::Key::space, none, button_focus),
            None
        );
        let popover_focus = FocusContext {
            popover_open: true,
            ..Default::default()
        };
        assert_eq!(
            classify_shortcut_with_focus(gdk::Key::Escape, none, popover_focus),
            None
        );
        assert_eq!(
            classify_shortcut_with_focus(gdk::Key::Return, none, popover_focus),
            None
        );
        assert_eq!(
            classify_shortcut_with_focus(gdk::Key::space, none, popover_focus),
            None
        );

        let ctrl = gdk::ModifierType::CONTROL_MASK;
        let ctrl_shift = ctrl | gdk::ModifierType::SHIFT_MASK;
        assert_eq!(
            classify_shortcut(gdk::Key::comma, ctrl, false),
            Some(ShortcutAction::OpenPreferences)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::comma, ctrl, true),
            Some(ShortcutAction::OpenPreferences)
        );
        assert_eq!(
            classify_shortcut_with_focus(gdk::Key::comma, ctrl, popover_focus),
            None
        );
        assert_eq!(classify_shortcut(gdk::Key::comma, ctrl_shift, false), None);
        assert_eq!(
            classify_shortcut(gdk::Key::F11, none, false),
            Some(ShortcutAction::ToggleFullscreen)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::F11, none, true),
            Some(ShortcutAction::ToggleFullscreen)
        );
        assert_eq!(
            classify_shortcut_with_focus(gdk::Key::F11, none, popover_focus),
            None
        );
        assert_eq!(
            classify_shortcut(gdk::Key::e, ctrl_shift, false),
            Some(ShortcutAction::ExportPortable)
        );
        assert_eq!(
            classify_shortcut(gdk::Key::e, ctrl, false),
            Some(ShortcutAction::Export)
        );
        assert_eq!(
            classify_shortcut_with_focus(gdk::Key::e, ctrl, popover_focus),
            None
        );
        assert_eq!(
            classify_shortcut_with_focus(gdk::Key::e, ctrl_shift, popover_focus),
            None
        );
        assert_eq!(classify_shortcut(gdk::Key::e, ctrl_shift, true), None);
        assert_eq!(
            classify_shortcut(gdk::Key::i, ctrl_shift, false),
            Some(ShortcutAction::ImportFolder)
        );
        assert_eq!(
            classify_shortcut_with_focus(gdk::Key::i, ctrl_shift, popover_focus),
            None
        );
        assert_eq!(classify_shortcut(gdk::Key::i, ctrl_shift, true), None);
    }
}
