use super::*;
use crate::command::EditDelta;
use std::collections::HashSet;

#[test]
fn test_all_adjustment_ids_unique_and_complete() {
    let specs = all_slider_specs();
    assert_eq!(specs.len(), 33);
    assert_eq!(AdjustmentId::ALL.len(), 33);

    let mut seen_ids = HashSet::new();
    let mut seen_keys = HashSet::new();
    for spec in &specs {
        assert!(seen_ids.insert(spec.id), "duplicate AdjustmentId: {:?}", spec.id);
        assert!(
            seen_keys.insert(spec.key.clone()),
            "duplicate canonical key: {}",
            spec.key
        );
        assert_eq!(spec.key, spec.id.canonical_key());
        assert_eq!(AdjustmentId::from_key(&spec.key), Some(spec.id));
        if let Some(alias) = spec.id.legacy_alias() {
            assert_eq!(AdjustmentId::from_key(alias), Some(spec.id));
        }
    }
}

#[test]
fn test_edit_settings_default_matches_every_slider_spec() {
    let defaults = EditSettings::default();
    for spec in all_slider_specs() {
        let actual = defaults.get_scalar(spec.id);
        assert!(
            (actual - spec.default).abs() < 1e-6,
            "default mismatch for {:?}: EditSettings={} vs SliderSpec={}",
            spec.id,
            actual,
            spec.default
        );
    }
}

#[test]
fn test_get_set_scalar_roundtrip_and_isolation() {
    let base = EditSettings::default();
    for spec in all_slider_specs() {
        let mut edits = base.clone();
        let target = if (spec.max - spec.default).abs() > 1e-3 {
            spec.default + (spec.max - spec.default) * 0.5
        } else {
            spec.min + (spec.default - spec.min) * 0.5
        };
        edits.set_scalar(spec.id, target);
        assert!(
            (edits.get_scalar(spec.id) - target).abs() < 1e-3,
            "scalar roundtrip failed for {:?}",
            spec.id
        );
        // Verify no aliasing across other adjustment fields
        for other in AdjustmentId::ALL {
            if *other != spec.id {
                assert_eq!(
                    edits.get_scalar(*other),
                    base.get_scalar(*other),
                    "mutating {:?} unexpectedly modified {:?}",
                    spec.id,
                    other
                );
            }
        }
    }
}

#[test]
fn test_edit_delta_from_scalar_matches_set_scalar() {
    for spec in all_slider_specs() {
        let test_val = if (spec.max - spec.default).abs() > 1e-3 {
            spec.max
        } else {
            spec.min
        };
        let mut via_setter = EditSettings::default();
        via_setter.set_scalar(spec.id, test_val);

        let mut via_delta = EditSettings::default();
        EditDelta::from_scalar(spec.id, test_val).apply_to(&mut via_delta);
        assert_eq!(
            via_delta, via_setter,
            "EditDelta::from_scalar diverged from set_scalar for {:?}",
            spec.id
        );
    }
}

#[test]
fn test_all_slider_specs_property_invariants() {
    for spec in all_slider_specs() {
        assert!(spec.hard_min <= spec.min, "{:?}: hard_min > min", spec.id);
        assert!(spec.min <= spec.default, "{:?}: min > default", spec.id);
        assert!(spec.default <= spec.max, "{:?}: default > max", spec.id);
        assert!(spec.max <= spec.hard_max, "{:?}: max > hard_max", spec.id);

        // 1. Boundary anchoring
        assert!(
            (spec.normalized_to_value(0.0) - spec.min).abs() < 1e-6,
            "{:?}: norm 0.0 -> {} != min {}",
            spec.id,
            spec.normalized_to_value(0.0),
            spec.min
        );
        assert!(
            (spec.normalized_to_value(1.0) - spec.max).abs() < 1e-6,
            "{:?}: norm 1.0 -> {} != max {}",
            spec.id,
            spec.normalized_to_value(1.0),
            spec.max
        );

        // 2. Monotonicity across 1,001 samples in [0.0, 1.0]
        let mut prev = spec.normalized_to_value(0.0);
        for i in 1..=1000 {
            let t = i as f64 / 1000.0;
            let val = spec.normalized_to_value(t);
            assert!(
                val >= prev - 1e-9,
                "{:?}: non-monotonic at t={}: {} < {}",
                spec.id,
                t,
                val,
                prev
            );
            prev = val;
        }

        // 3. Default round-trip
        let dn = spec.default_norm();
        assert!((0.0..=1.0).contains(&dn), "{:?}: default_norm out of [0,1]", spec.id);
        let rt = spec.normalized_to_value(dn);
        assert!(
            (rt - spec.default).abs() < 1e-6,
            "{:?}: default roundtrip {} -> {} != {}",
            spec.id,
            dn,
            rt,
            spec.default
        );

        // 4. NaN & infinity sanitization
        assert_eq!(spec.normalized_to_value(f64::NAN), spec.default);
        assert_eq!(spec.normalized_to_value(f64::INFINITY), spec.default);
        assert_eq!(spec.normalized_to_value(f64::NEG_INFINITY), spec.default);
        assert!((spec.value_to_normalized(f64::NAN) - dn).abs() < 1e-9);
        assert_eq!(spec.clamp_hard(f64::NAN), spec.default);
        assert_eq!(spec.clamp_hard(f64::INFINITY), spec.default);
        assert_eq!(spec.clamp_hard(spec.hard_max + 1000.0), spec.hard_max);
        assert_eq!(spec.clamp_hard(spec.hard_min - 1000.0), spec.hard_min);
        let _ = spec.format_value(f64::NAN);
    }
}

#[test]
fn test_scale_mode_curves_monotonic_and_invertible() {
    let base = slider_spec(AdjustmentId::SharpeningRadius);
    let log_spec = SliderSpec {
        scale: SliderScale::Logarithmic,
        step: 0.0,
        ..base.clone()
    };
    assert!((log_spec.normalized_to_value(0.0) - 0.5).abs() < 1e-9);
    assert!((log_spec.normalized_to_value(1.0) - 3.0).abs() < 1e-9);
    let log_mid = log_spec.normalized_to_value(0.5);
    assert!((log_mid - (0.5 * 3.0_f64).sqrt()).abs() < 1e-6);
    assert!((log_spec.value_to_normalized(log_mid) - 0.5).abs() < 1e-6);
    assert!((log_spec.normalized_to_value(log_spec.default_norm()) - 1.0).abs() < 1e-6);

    let pow_spec = SliderSpec {
        scale: SliderScale::Power { gamma: 2.0 },
        step: 0.0,
        ..slider_spec(AdjustmentId::SharpeningAmount)
    };
    assert!((pow_spec.normalized_to_value(0.5) - 25.0).abs() < 1e-6);
    assert!((pow_spec.value_to_normalized(25.0) - 0.5).abs() < 1e-6);

    let sym_spec = SliderSpec {
        scale: SliderScale::SymmetricPower { gamma: 2.0 },
        step: 0.0,
        ..slider_spec(AdjustmentId::Exposure)
    };
    assert_eq!(sym_spec.default_norm(), 0.5);
    assert!((sym_spec.normalized_to_value(0.5) - 0.0).abs() < 1e-9);
    assert!((sym_spec.normalized_to_value(0.75) - 0.75).abs() < 1e-6);
    assert!((sym_spec.normalized_to_value(0.25) + 0.75).abs() < 1e-6);
    assert!((sym_spec.value_to_normalized(0.75) - 0.75).abs() < 1e-6);
    assert!((sym_spec.value_to_normalized(-0.75) - 0.25).abs() < 1e-6);
}

#[test]
fn test_mired_conversion_bounds_and_midpoint() {
    let n_2000 = kelvin_to_mired_norm(2000.0);
    let n_20000 = kelvin_to_mired_norm(20000.0);
    assert!((n_2000 - 0.0).abs() < 1e-4);
    assert!((n_20000 - 1.0).abs() < 1e-4);
    assert_eq!(mired_norm_to_kelvin(0.0), 2000.0);
    assert_eq!(mired_norm_to_kelvin(1.0), 20000.0);

    let norm = kelvin_to_mired_norm(5500.0);
    assert_eq!(mired_norm_to_kelvin(norm), 5500.0);
}

#[test]
fn test_descriptor_and_slider_spec_formatting() {
    let exp = slider_spec(AdjustmentId::Exposure);
    assert_eq!(exp.format_value(0.5), "+0.50 EV");
    assert_eq!(exp.format_value(-1.25), "-1.25 EV");
    assert_eq!(exp.format_value(0.0), "0.00 EV");
    assert_eq!(exp.format_value(-0.001), "0.00 EV");

    let temp = slider_spec(AdjustmentId::Temperature);
    assert_eq!(temp.format_value(5500.0), "5500 K");

    let lut = slider_spec(AdjustmentId::LutIntensity);
    assert_eq!(lut.format_value(1.0), "100%");
    assert_eq!(lut.format_value(0.35), "35%");

    let depth = slider_spec(AdjustmentId::PrintProcessDepth);
    assert_eq!(depth.format_value(100.0), "100%");

    let angle = slider_spec(AdjustmentId::CropAngle);
    assert_eq!(angle.format_value(-12.5), "-12.5°");

    let grain = slider_spec(AdjustmentId::GrainSize);
    assert_eq!(grain.format_value(1.25), "1.25x");

    let radius = slider_spec(AdjustmentId::SharpeningRadius);
    assert_eq!(radius.format_value(1.0), "1.0 px");
}

#[test]
fn test_legacy_adjustments_backwards_compatibility() {
    let legacy = all_adjustments();
    assert_eq!(legacy.len(), 19);
    assert_eq!(get_adjustment("exposure").unwrap().category, WorkspaceCategory::Light);
    assert_eq!(get_adjustment("sharpen_amount").unwrap().id, "sharpen_amount");
    assert_eq!(get_adjustment("sharpening_amount").unwrap().id, "sharpening_amount");
    assert_eq!(get_adjustment("emulsion_exp").unwrap().id, "emulsion_exp");
    assert_eq!(get_adjustment("emulsion_exposure").unwrap().id, "emulsion_exposure");
    assert_eq!(get_adjustment("defringe_amount").unwrap().max, 100.0);
}
