use firstproof_engine::{
    CalibratedGrainDefaults, EditSettings, EmulsionArchetype, EmulsionCatalogEntry,
    EmulsionFormat, EmulsionFormatEntry, EnlargerFilterEntry, EnlargerFilterMode,
    PrintMediaCatalogEntry, PrintMediaMode, RemjetBackingEntry, RemjetBackingMode,
};

#[uniffi::export]
pub fn get_emulsion_catalog() -> Vec<EmulsionCatalogEntry> {
    firstproof_engine::emulsion_catalog()
}

#[uniffi::export]
pub fn get_emulsion_formats_for_archetype(
    archetype: EmulsionArchetype,
) -> Vec<EmulsionFormatEntry> {
    firstproof_engine::emulsion_formats_for_archetype(archetype)
}

#[uniffi::export]
pub fn get_remjet_backing_catalog() -> Vec<RemjetBackingEntry> {
    firstproof_engine::remjet_backing_catalog()
}

#[uniffi::export]
pub fn get_print_media_catalog() -> Vec<PrintMediaCatalogEntry> {
    firstproof_engine::print_media_catalog()
}

#[uniffi::export]
pub fn get_enlarger_filter_catalog() -> Vec<EnlargerFilterEntry> {
    firstproof_engine::enlarger_filter_catalog()
}

#[uniffi::export]
pub fn emulsion_calibrated_grain_defaults(
    archetype: EmulsionArchetype,
) -> CalibratedGrainDefaults {
    firstproof_engine::emulsion_calibrated_grain_defaults(archetype)
}

#[uniffi::export]
pub fn clamp_emulsion_format(
    archetype: EmulsionArchetype,
    format: EmulsionFormat,
) -> EmulsionFormat {
    firstproof_engine::clamp_emulsion_format(archetype, format)
}

#[uniffi::export]
pub fn emulsion_description_text(archetype: EmulsionArchetype) -> String {
    firstproof_engine::emulsion_description(archetype).to_string()
}

#[uniffi::export]
pub fn print_media_description_text(media: PrintMediaMode) -> String {
    firstproof_engine::print_media_description(media).to_string()
}

#[uniffi::export]
pub fn is_monochrome_active(emulsion: EmulsionArchetype, print_media: PrintMediaMode) -> bool {
    firstproof_engine::is_monochrome_active(emulsion, print_media)
}

#[uniffi::export]
pub fn has_active_emulsion_edits(edits: &EditSettings) -> bool {
    firstproof_engine::has_active_emulsion_edits(edits)
}

#[uniffi::export]
pub fn has_active_print_edits(edits: &EditSettings) -> bool {
    firstproof_engine::has_active_print_edits(edits)
}

#[uniffi::export]
pub fn apply_emulsion_archetype_to_edits(
    edits: &EditSettings,
    archetype: EmulsionArchetype,
) -> EditSettings {
    let mut next = edits.clone();
    firstproof_engine::apply_emulsion_archetype(&mut next, archetype);
    next
}

#[uniffi::export]
pub fn reset_emulsion_in_edits(edits: &EditSettings) -> EditSettings {
    let mut next = edits.clone();
    firstproof_engine::reset_emulsion_edits(&mut next);
    next
}

#[uniffi::export]
pub fn reset_print_media_in_edits(edits: &EditSettings) -> EditSettings {
    let mut next = edits.clone();
    firstproof_engine::reset_print_media_edits(&mut next);
    next
}

#[uniffi::export]
pub fn format_emulsion_history_title(archetype: EmulsionArchetype) -> String {
    firstproof_engine::format_emulsion_history_title(archetype)
}

#[uniffi::export]
pub fn format_emulsion_format_history_title(
    archetype: EmulsionArchetype,
    format: EmulsionFormat,
) -> String {
    firstproof_engine::format_emulsion_format_history_title(archetype, format)
}

#[uniffi::export]
pub fn format_remjet_history_title(mode: RemjetBackingMode) -> String {
    firstproof_engine::format_remjet_history_title(mode)
}

#[uniffi::export]
pub fn format_print_media_history_title(media: PrintMediaMode) -> String {
    firstproof_engine::format_print_media_history_title(media)
}

#[uniffi::export]
pub fn format_enlarger_filter_history_title(filter: EnlargerFilterMode) -> String {
    firstproof_engine::format_enlarger_filter_history_title(filter)
}
