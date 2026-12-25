uniffi::setup_scaffolding!("firstproof_core");

pub mod raw;
pub mod raw_decoder;
pub mod xmp;
pub mod takeout;
pub mod db;
pub use firstproof_engine::lensfun;
pub mod export;
pub mod color;
pub mod auto;
pub mod lut;
pub mod curve;
pub mod gainmap;
pub mod synthetic;
pub mod checksum;
pub mod dng;
pub mod persist_queue;
pub mod proof;
pub mod sidecar_io;
pub mod thumbnail;
pub mod trash;

pub use proof::{IccProfileRecord, ProofIntent};
pub use lut::LutRecord;

pub use firstproof_engine::{
    all_adjustments, all_slider_specs, get_adjustment, kelvin_to_mired_norm,
    mired_norm_to_kelvin, slider_spec, AdjustmentDescriptor, AdjustmentId, AlbumRecord,
    CameraCountRecord, CatalogSortOrder, CollectionMembership, EqualityOp, MatchMode, NumericOp,
    PredicateRule, ScaleMode, ShaderUniformsRaw, SliderCategory, SliderScale, SliderSpec,
    SmartAlbumQuery, SmartAlbumRecord, StringMatchOp, UniformPackContext, WorkspaceCategory,
    evaluate_all_curves_lut, evaluate_curve_lut, AllCurvesLutRecord,
    CommandResponse, CropAspectRatioPreset, CurvePointRecord, DarkroomCommand, DemosaicQuality,
    EditDelta, EditSettings, EmulsionArchetype, EmulsionFormat, EmulsionGrainMode,
    EnlargerFilterMode, EvHistogramRecord, ExifOrientationRecord, ExportColorSpace, ExportRenderingIntent,
    PrintMediaMode, RemjetBackingMode, RenderTier, ToneCurvesRecord, WhiteBalancePreset,
    WhiteBalanceResult,
};

pub use lensfun::LensCorrectionCoefficients;


pub mod ffi;

pub use db::PhotoRecord;
pub use ffi::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_edits_cache_signature_and_modification_detection() {
        let default_edits = EditSettings::default();
        assert!(!edits_has_modifications(&default_edits, None, None));
        assert!(!edits_has_modifications(&default_edits, Some(5500.0), Some(0.0)));

        let sig1 = edits_cache_signature(&default_edits);
        assert!(!sig1.is_empty());
        assert!(sig1.contains("perspective_vertical"));
        assert!(sig1.contains("crop_constrain"));

        // Changing perspective alters signature and triggers modification detection
        let mut modified = default_edits.clone();
        modified.perspective_vertical = 12.0;
        let sig2 = edits_cache_signature(&modified);
        assert_ne!(sig1, sig2);
        assert!(edits_has_modifications(&modified, None, None));

        // Changing crop alters signature
        let mut cropped = default_edits.clone();
        cropped.crop_left = 0.1;
        cropped.crop_right = 0.9;
        let sig3 = edits_cache_signature(&cropped);
        assert_ne!(sig1, sig3);
        assert_ne!(sig2, sig3);
        assert!(edits_has_modifications(&cropped, None, None));
    }
}

