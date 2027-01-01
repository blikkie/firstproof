//! Pure cross-platform keyboard shortcut and undo-stack routing reducer.
//!
//! Shared between Linux (`firstproof-linux/src/shortcuts.rs`) and macOS (`MainView.swift`,
//! `AppViewModel.swift`) so focus shielding, Escape precedence, mode-gated hotkeys, and
//! darkroom-vs-catalog undo routing execute identically on both platforms.

use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShortcutAppMode {
    Grid,
    Detail,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShortcutStatus {
    Pick,
    Reject,
    None,
}

impl ShortcutStatus {
    #[inline]
    pub fn as_title_str(self) -> &'static str {
        match self {
            Self::Pick => "Pick",
            Self::Reject => "Reject",
            Self::None => "None",
        }
    }

    #[inline]
    pub fn as_lowercase_str(self) -> &'static str {
        match self {
            Self::Pick => "pick",
            Self::Reject => "reject",
            Self::None => "none",
        }
    }
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortcutKeyInput {
    pub key: String,
    pub primary_mod: bool,
    pub shift: bool,
    pub alt: bool,
    pub super_mod: bool,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortcutFocusContext {
    pub text_input: bool,
    pub popover_open: bool,
    pub interactive_control: bool,
    pub active_slider_scrub: bool,
    pub crop_active: bool,
    pub wb_eyedropper_active: bool,
    pub bulk_selection_active: bool,
    pub has_selected_photos: bool,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UndoStackTarget {
    Darkroom,
    Catalog,
    None,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShortcutAction {
    SetRating { rating: i32 },
    SetStatus { status: ShortcutStatus },
    FlipCropOrientation,
    ToggleCrop,
    CommitCrop,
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
    ToggleLibrarySidebar,
    ToggleHistogram,
    ToggleClippingOverlay,
    ToggleSoftProof,
    ToggleGamutWarning,
    Export,
    ExportPortable,
    Print,
    PrintPdf,
    BlurTextInput,
    CancelSliderScrub,
    CancelWbEyedropper,
    CancelCrop,
    ExitBulkSelection,
    ClearSelection,
    PrevPhoto,
    NextPhoto,
    MoveUp,
    MoveDown,
}

fn normalize_key(raw: &str) -> String {
    match raw {
        " " => "space".to_string(),
        other => match other.to_ascii_lowercase().as_str() {
            "enter" => "return".to_string(),
            "esc" => "escape".to_string(),
            "+" => "=".to_string(),
            k => k.to_string(),
        },
    }
}

/// Resolves a normalized keyboard event into a semantic [`ShortcutAction`], enforcing focus
/// shielding, Escape precedence, and Grid/Detail mode gating.
pub fn resolve_shortcut_action(
    input: ShortcutKeyInput,
    focus: ShortcutFocusContext,
    mode: ShortcutAppMode,
) -> Option<ShortcutAction> {
    let key = normalize_key(&input.key);
    let is_detail = mode == ShortcutAppMode::Detail;

    if input.primary_mod && !input.alt && !input.super_mod {
        return match key.as_str() {
            "," if !input.shift && !focus.popover_open => Some(ShortcutAction::OpenPreferences),
            "o" if input.shift => Some(ShortcutAction::OpenFolder),
            "o" => Some(ShortcutAction::OpenPhoto),
            "i" if input.shift && !focus.text_input && !focus.popover_open => {
                Some(ShortcutAction::ImportFolder)
            }
            "e" if input.shift && !focus.text_input && !focus.popover_open => {
                Some(ShortcutAction::ExportPortable)
            }
            "e" if !focus.text_input && !focus.popover_open => Some(ShortcutAction::Export),
            "p" if input.shift && !focus.text_input => Some(ShortcutAction::PrintPdf),
            "p" if !focus.text_input => Some(ShortcutAction::Print),
            _ if focus.text_input => None,
            "z" if input.shift => Some(ShortcutAction::Redo),
            "z" => Some(ShortcutAction::Undo),
            "r" if input.shift && is_detail => Some(ShortcutAction::ResetAllEdits),
            "c" if input.shift && is_detail => Some(ShortcutAction::CopyEdits),
            "v" if input.shift && is_detail => Some(ShortcutAction::PasteEdits),
            "u" if !input.shift && is_detail => Some(ShortcutAction::AutoTone),
            "y" if input.shift && is_detail => Some(ShortcutAction::ToggleGamutWarning),
            "y" if is_detail => Some(ShortcutAction::ToggleSoftProof),
            "a" => Some(ShortcutAction::SelectAll),
            "d" => Some(ShortcutAction::DeselectAll),
            "0" if is_detail => Some(ShortcutAction::ZoomFit),
            "=" if is_detail => Some(ShortcutAction::ZoomIn),
            "-" if is_detail => Some(ShortcutAction::ZoomOut),
            "[" if is_detail => Some(ShortcutAction::RotateCcw),
            "]" if is_detail => Some(ShortcutAction::RotateCw),
            _ => None,
        };
    }

    if !input.primary_mod && !input.alt && !input.super_mod && !focus.popover_open && key == "f11" {
        return Some(ShortcutAction::ToggleFullscreen);
    }

    if !input.alt && !input.super_mod && key == "escape" {
        if focus.popover_open {
            return None;
        }
        return if focus.text_input {
            Some(ShortcutAction::BlurTextInput)
        } else if focus.active_slider_scrub {
            Some(ShortcutAction::CancelSliderScrub)
        } else if focus.wb_eyedropper_active {
            Some(ShortcutAction::CancelWbEyedropper)
        } else if focus.crop_active {
            Some(ShortcutAction::CancelCrop)
        } else if is_detail {
            Some(ShortcutAction::ViewGrid)
        } else if focus.bulk_selection_active {
            Some(ShortcutAction::ExitBulkSelection)
        } else if focus.has_selected_photos {
            Some(ShortcutAction::ClearSelection)
        } else {
            None
        };
    }

    if focus.text_input || focus.popover_open || input.alt || input.super_mod || input.primary_mod {
        return None;
    }

    match key.as_str() {
        "0" => Some(ShortcutAction::SetRating { rating: 0 }),
        "1" => Some(ShortcutAction::SetRating { rating: 1 }),
        "2" => Some(ShortcutAction::SetRating { rating: 2 }),
        "3" => Some(ShortcutAction::SetRating { rating: 3 }),
        "4" => Some(ShortcutAction::SetRating { rating: 4 }),
        "5" => Some(ShortcutAction::SetRating { rating: 5 }),
        "p" => Some(ShortcutAction::SetStatus {
            status: ShortcutStatus::Pick,
        }),
        "u" => Some(ShortcutAction::SetStatus {
            status: ShortcutStatus::None,
        }),
        "x" if is_detail && focus.crop_active => Some(ShortcutAction::FlipCropOrientation),
        "x" => Some(ShortcutAction::SetStatus {
            status: ShortcutStatus::Reject,
        }),
        "c" if is_detail => Some(ShortcutAction::ToggleCrop),
        "z" if is_detail => Some(ShortcutAction::ToggleZoom100),
        "g" => Some(ShortcutAction::ViewGrid),
        "e" | "d" => Some(ShortcutAction::ViewDetail),
        "return" if !focus.interactive_control => {
            if is_detail && focus.crop_active {
                Some(ShortcutAction::CommitCrop)
            } else if !is_detail {
                Some(ShortcutAction::ViewDetail)
            } else {
                None
            }
        }
        "space" if !focus.interactive_control && !is_detail => {
            Some(ShortcutAction::ToggleBulkSelect)
        }
        "l" => Some(ShortcutAction::ToggleLibrarySidebar),
        "h" if is_detail => Some(ShortcutAction::ToggleHistogram),
        "j" if is_detail => Some(ShortcutAction::ToggleClippingOverlay),
        "[" if is_detail => Some(ShortcutAction::RotateCcw),
        "]" if is_detail => Some(ShortcutAction::RotateCw),
        "\\" if is_detail => Some(ShortcutAction::ToggleOriginal),
        "left" => Some(ShortcutAction::PrevPhoto),
        "right" => Some(ShortcutAction::NextPhoto),
        "up" => Some(ShortcutAction::MoveUp),
        "down" => Some(ShortcutAction::MoveDown),
        _ => None,
    }
}

/// Routes Undo/Redo commands to the active history stack for the current mode.
#[inline]
pub fn resolve_undo_stack_target(
    mode: ShortcutAppMode,
    can_darkroom: bool,
    can_catalog: bool,
) -> UndoStackTarget {
    match mode {
        ShortcutAppMode::Detail => {
            if can_darkroom {
                UndoStackTarget::Darkroom
            } else if can_catalog {
                UndoStackTarget::Catalog
            } else {
                UndoStackTarget::None
            }
        }
        ShortcutAppMode::Grid => {
            if can_catalog {
                UndoStackTarget::Catalog
            } else {
                UndoStackTarget::None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(k: &str) -> ShortcutKeyInput {
        ShortcutKeyInput {
            key: k.to_string(),
            primary_mod: false,
            shift: false,
            alt: false,
            super_mod: false,
        }
    }

    fn ctrl(k: &str, shift: bool) -> ShortcutKeyInput {
        ShortcutKeyInput {
            key: k.to_string(),
            primary_mod: true,
            shift,
            alt: false,
            super_mod: false,
        }
    }

    #[test]
    fn shields_shortcuts_in_text_inputs_and_popovers() {
        let text = ShortcutFocusContext {
            text_input: true,
            ..Default::default()
        };
        for k in ["1", "p", "x", "u", "g", "e", "l", "\\", "space", "return"] {
            assert_eq!(
                resolve_shortcut_action(key(k), text, ShortcutAppMode::Detail),
                None,
                "key {k} must be shielded in text input"
            );
        }
        assert_eq!(
            resolve_shortcut_action(ctrl("z", false), text, ShortcutAppMode::Detail),
            None
        );
        assert_eq!(
            resolve_shortcut_action(ctrl("o", false), text, ShortcutAppMode::Detail),
            Some(ShortcutAction::OpenPhoto)
        );
        assert_eq!(
            resolve_shortcut_action(key("escape"), text, ShortcutAppMode::Detail),
            Some(ShortcutAction::BlurTextInput)
        );

        let pop = ShortcutFocusContext {
            popover_open: true,
            ..Default::default()
        };
        assert_eq!(
            resolve_shortcut_action(key("escape"), pop, ShortcutAppMode::Detail),
            None
        );
        assert_eq!(
            resolve_shortcut_action(key("f11"), pop, ShortcutAppMode::Grid),
            None
        );
        assert_eq!(
            resolve_shortcut_action(ctrl(",", false), pop, ShortcutAppMode::Grid),
            None
        );
    }

    #[test]
    fn escape_follows_strict_precedence() {
        let all_active = ShortcutFocusContext {
            text_input: true,
            active_slider_scrub: true,
            wb_eyedropper_active: true,
            crop_active: true,
            bulk_selection_active: true,
            has_selected_photos: true,
            ..Default::default()
        };
        assert_eq!(
            resolve_shortcut_action(key("escape"), all_active, ShortcutAppMode::Detail),
            Some(ShortcutAction::BlurTextInput)
        );

        let scrub = ShortcutFocusContext {
            active_slider_scrub: true,
            wb_eyedropper_active: true,
            crop_active: true,
            ..Default::default()
        };
        assert_eq!(
            resolve_shortcut_action(key("escape"), scrub, ShortcutAppMode::Detail),
            Some(ShortcutAction::CancelSliderScrub)
        );

        let wb = ShortcutFocusContext {
            wb_eyedropper_active: true,
            crop_active: true,
            ..Default::default()
        };
        assert_eq!(
            resolve_shortcut_action(key("escape"), wb, ShortcutAppMode::Detail),
            Some(ShortcutAction::CancelWbEyedropper)
        );

        let crop = ShortcutFocusContext {
            crop_active: true,
            ..Default::default()
        };
        assert_eq!(
            resolve_shortcut_action(key("escape"), crop, ShortcutAppMode::Detail),
            Some(ShortcutAction::CancelCrop)
        );

        assert_eq!(
            resolve_shortcut_action(key("escape"), Default::default(), ShortcutAppMode::Detail),
            Some(ShortcutAction::ViewGrid)
        );

        let bulk = ShortcutFocusContext {
            bulk_selection_active: true,
            has_selected_photos: true,
            ..Default::default()
        };
        assert_eq!(
            resolve_shortcut_action(key("escape"), bulk, ShortcutAppMode::Grid),
            Some(ShortcutAction::ExitBulkSelection)
        );

        let sel = ShortcutFocusContext {
            has_selected_photos: true,
            ..Default::default()
        };
        assert_eq!(
            resolve_shortcut_action(key("escape"), sel, ShortcutAppMode::Grid),
            Some(ShortcutAction::ClearSelection)
        );
        assert_eq!(
            resolve_shortcut_action(key("escape"), Default::default(), ShortcutAppMode::Grid),
            None
        );
    }

    #[test]
    fn context_sensitive_keys_and_detail_gating() {
        let crop = ShortcutFocusContext {
            crop_active: true,
            ..Default::default()
        };
        assert_eq!(
            resolve_shortcut_action(key("x"), crop, ShortcutAppMode::Detail),
            Some(ShortcutAction::FlipCropOrientation)
        );
        assert_eq!(
            resolve_shortcut_action(key("x"), crop, ShortcutAppMode::Grid),
            Some(ShortcutAction::SetStatus {
                status: ShortcutStatus::Reject
            })
        );
        assert_eq!(
            resolve_shortcut_action(key("return"), crop, ShortcutAppMode::Detail),
            Some(ShortcutAction::CommitCrop)
        );
        assert_eq!(
            resolve_shortcut_action(key("enter"), Default::default(), ShortcutAppMode::Grid),
            Some(ShortcutAction::ViewDetail)
        );

        let btn = ShortcutFocusContext {
            interactive_control: true,
            ..Default::default()
        };
        assert_eq!(
            resolve_shortcut_action(key("space"), btn, ShortcutAppMode::Grid),
            None
        );
        assert_eq!(
            resolve_shortcut_action(key("return"), btn, ShortcutAppMode::Grid),
            None
        );
        assert_eq!(
            resolve_shortcut_action(key(" "), Default::default(), ShortcutAppMode::Grid),
            Some(ShortcutAction::ToggleBulkSelect)
        );
        assert_eq!(
            resolve_shortcut_action(key("space"), Default::default(), ShortcutAppMode::Detail),
            None
        );

        for detail_only in ["c", "z", "h", "j", "[", "]", "\\"] {
            assert_eq!(
                resolve_shortcut_action(key(detail_only), Default::default(), ShortcutAppMode::Grid),
                None
            );
            assert!(
                resolve_shortcut_action(key(detail_only), Default::default(), ShortcutAppMode::Detail)
                    .is_some()
            );
        }
        assert_eq!(
            resolve_shortcut_action(ctrl("u", false), Default::default(), ShortcutAppMode::Grid),
            None
        );
        assert_eq!(
            resolve_shortcut_action(ctrl("u", false), Default::default(), ShortcutAppMode::Detail),
            Some(ShortcutAction::AutoTone)
        );
        assert_eq!(
            resolve_shortcut_action(ctrl("+", false), Default::default(), ShortcutAppMode::Detail),
            Some(ShortcutAction::ZoomIn)
        );
    }

    #[test]
    fn routes_undo_stack_by_mode_and_availability() {
        assert_eq!(
            resolve_undo_stack_target(ShortcutAppMode::Detail, true, true),
            UndoStackTarget::Darkroom
        );
        assert_eq!(
            resolve_undo_stack_target(ShortcutAppMode::Detail, false, true),
            UndoStackTarget::Catalog
        );
        assert_eq!(
            resolve_undo_stack_target(ShortcutAppMode::Detail, false, false),
            UndoStackTarget::None
        );
        assert_eq!(
            resolve_undo_stack_target(ShortcutAppMode::Grid, true, true),
            UndoStackTarget::Catalog
        );
        assert_eq!(
            resolve_undo_stack_target(ShortcutAppMode::Grid, true, false),
            UndoStackTarget::None
        );
    }
}
