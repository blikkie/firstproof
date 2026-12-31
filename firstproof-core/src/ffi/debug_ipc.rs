use firstproof_app_core::{DebugEditCommandOutcome, DebugStateSnapshotInput};
use firstproof_engine::EditSettings;

/// Builds the canonical Debug IPC `stateSnapshot` JSON string shared across macOS and Linux.
#[uniffi::export]
pub fn build_debug_state_snapshot_json(input: DebugStateSnapshotInput) -> String {
    firstproof_app_core::build_debug_state_snapshot_json(&input)
}

/// Routes an edit-mutating Debug IPC JSON command through `firstproof_engine::command::DarkroomCommand`.
/// Returns an explicit [`DebugEditCommandResult`] with `error_message` on invalid JSON or non-edit commands.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct DebugEditCommandResult {
    pub ok: bool,
    pub error_message: Option<String>,
    pub outcome: Option<DebugEditCommandOutcome>,
}

#[uniffi::export]
pub fn apply_debug_edit_command_json(
    edits: &EditSettings,
    request_json: String,
) -> DebugEditCommandResult {
    match firstproof_app_core::apply_debug_edit_command_json(edits, &request_json) {
        Ok(outcome) => DebugEditCommandResult {
            ok: true,
            error_message: None,
            outcome: Some(outcome),
        },
        Err(msg) => DebugEditCommandResult {
            ok: false,
            error_message: Some(msg),
            outcome: None,
        },
    }
}
