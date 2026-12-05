use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=assets/pinflow.ico");

    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
        let manifest_path = manifest_dir.join("app.manifest");
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg=/MANIFESTINPUT:{}",
            manifest_path.display()
        );

        let ico_path = manifest_dir.join("assets").join("pinflow.ico");
        if ico_path.exists() {
            if let Some(rc_exe) = find_rc_exe() {
                let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
                let rc_path = out_dir.join("pinflow_icon.rc");
                let res_path = out_dir.join("pinflow_icon.res");
                let escaped_ico = ico_path.display().to_string().replace('\\', "\\\\");
                fs::write(&rc_path, format!("1 ICON \"{escaped_ico}\"\n"))
                    .expect("write rc file");
                let status = Command::new(&rc_exe)
                    .arg("/nologo")
                    .arg("/fo")
                    .arg(&res_path)
                    .arg(&rc_path)
                    .status()
                    .expect("run rc.exe");
                assert!(status.success(), "rc.exe failed with {status}");
                println!("cargo:rustc-link-arg={}", res_path.display());
            } else {
                println!("cargo:warning=rc.exe not found; skipping executable icon resource");
            }
        }
    }
}

fn find_rc_exe() -> Option<PathBuf> {
    if Command::new("rc.exe")
        .arg("/?")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok()
    {
        return Some(PathBuf::from("rc.exe"));
    }

    let kits_bin = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = fs::read_dir(kits_bin) {
        let mut versions: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|e| e.path().join("x64").join("rc.exe"))
            .filter(|p| p.is_file())
            .collect();
        versions.sort();
        return versions.pop();
    }

    None
}
