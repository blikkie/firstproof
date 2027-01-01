use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=ui/window.blp");
    println!("cargo:rerun-if-changed=ui/style.css");
    println!("cargo:rerun-if-changed=ui/icons.gresource.xml");
    for svg in [
        "fp-flag-pick-symbolic.svg",
        "fp-flag-reject-symbolic.svg",
        "fp-star-filled-symbolic.svg",
        "fp-star-outline-symbolic.svg",
    ] {
        println!("cargo:rerun-if-changed=ui/icons/scalable/actions/{svg}");
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR must be set by Cargo"));
    let ui_out = out_dir.join("window.ui");

    let status = Command::new("blueprint-compiler")
        .args(["compile", "ui/window.blp", "--output"])
        .arg(&ui_out)
        .status()
        .expect("Failed to execute blueprint-compiler (install blueprint-compiler to build firstproof-linux)");

    if !status.success() {
        panic!("blueprint-compiler failed with exit status: {status}");
    }

    let res_out = out_dir.join("icons.gresource");
    let res_status = Command::new("glib-compile-resources")
        .args(["--sourcedir=ui/icons", "--target"])
        .arg(&res_out)
        .arg("ui/icons.gresource.xml")
        .status()
        .expect("Failed to execute glib-compile-resources (install libgio-2.0-dev-bin to build firstproof-linux)");

    if !res_status.success() {
        panic!("glib-compile-resources failed with exit status: {res_status}");
    }
}
