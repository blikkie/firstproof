use firstproof_app_core::{
    ShortcutAction, ShortcutAppMode, ShortcutFocusContext, ShortcutKeyInput, UndoStackTarget,
};

#[uniffi::export]
pub fn resolve_shortcut_action(
    input: ShortcutKeyInput,
    focus: ShortcutFocusContext,
    mode: ShortcutAppMode,
) -> Option<ShortcutAction> {
    firstproof_app_core::resolve_shortcut_action(input, focus, mode)
}

#[uniffi::export]
pub fn resolve_undo_stack_target(
    mode: ShortcutAppMode,
    can_darkroom: bool,
    can_catalog: bool,
) -> UndoStackTarget {
    firstproof_app_core::resolve_undo_stack_target(mode, can_darkroom, can_catalog)
}
