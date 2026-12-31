// Consolidated integration test harness for `firstproof-core`.
// Compiling all suites into one test binary avoids duplicating 22 ~65 MB test executables in `target/debug/deps/`.

mod integration {
    mod agx_shader_parity;
    mod android_shader_parity;
    mod architecture_fitness;
    mod binned_pipeline_parity;
    mod camera_profiles_parity;
    mod cli_command_test;
    mod color_invariants;
    mod core_wasm_parity;
    mod dcp_interpolation;
    mod dng_conversion_test;
    mod dng_opcode_test;
    mod dual_engine_synthetic_parity;
    mod emulsion_parity;
    mod grain_parity;
    mod import_consolidate_test;
    mod linear_response_limit_test;
    mod lut_library_test;
    mod macbeth_chart;
    mod print_media_parity;
    mod raw_vs_dng_intake_parity;
    mod sensor_noise_mitigation_parity;
    mod soft_proofing_test;
}
