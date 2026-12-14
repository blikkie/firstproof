use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=ui/window.blp");
    println!("cargo:rerun-if-changed=ui/style.css");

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
}
