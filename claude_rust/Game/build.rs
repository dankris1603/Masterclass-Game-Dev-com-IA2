use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let repo_root = manifest_dir.parent().unwrap_or(&manifest_dir);
    let cooker_script = repo_root.join("Tools").join("AssetCooker.py");
    let assets_dir = manifest_dir.join("Assets");

    println!("cargo:rerun-if-changed={}", cooker_script.display());
    println!("cargo:rerun-if-changed={}", assets_dir.display());

    let profile = env::var("PROFILE").unwrap_or_else(|_| "debug".to_string());
    let build_folder = match profile.as_str() {
        "release" => "Release",
        "dev-opt" => "Development",
        _ => "Debug",
    };

    let cooked_assets_dir = repo_root.join("Build").join(build_folder).join("assets");
    let _ = fs::create_dir_all(&cooked_assets_dir);

    // Also place an assets folder next to the Cargo target binary
    if let Ok(out_dir) = env::var("OUT_DIR") {
        let out_path = Path::new(&out_dir);
        if let Some(target_profile_dir) = out_path.ancestors().nth(3) {
            let _ = fs::create_dir_all(target_profile_dir.join("assets"));
        }
    }

    let venv_python = repo_root.join(".venv").join("Scripts").join("python.exe");
    let python_candidates = [
        venv_python.to_string_lossy().into_owned(),
        "python".to_string(),
        "py".to_string(),
    ];

    let mut ran = false;
    for py in &python_candidates {
        if let Ok(status) = Command::new(py)
            .arg(&cooker_script)
            .arg(&cooked_assets_dir)
            .status()
        {
            if status.success() {
                ran = true;
                break;
            }
        }
    }

    if !ran {
        println!(
            "cargo:warning=Python not found; skipping AssetCooker.py (Milestone 01 placeholder)."
        );
    }
}
