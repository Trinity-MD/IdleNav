use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("gnu") {
        return;
    }

    let out_dir = match env::var("OUT_DIR") {
        Ok(val) => PathBuf::from(val),
        Err(_) => return,
    };

    ensure_gnu_advapi32_stub(&out_dir);

    let Some(profile_dir) = find_profile_dir(&out_dir) else {
        return;
    };

    let dll_src = find_webview2_loader_dll(&profile_dir).or_else(find_in_cargo_registry);
    let Some(dll_src) = dll_src else {
        println!("cargo:warning=WebView2Loader.dll not found automatically for gnu target");
        return;
    };

    let dest_root = profile_dir.join("WebView2Loader.dll");
    let _ = fs::copy(&dll_src, &dest_root);

    let deps_dir = profile_dir.join("deps");
    if deps_dir.is_dir() {
        let _ = fs::copy(&dll_src, deps_dir.join("WebView2Loader.dll"));
    }
}

/// Walks ancestors of `OUT_DIR` to locate the `build` folder, returning its parent (`target/<triple>/<profile>`).
/// Works across both traditional (`build/<pkg>-<hash>/out`) and newer Cargo (`build/<pkg>/<hash>/out`) layouts.
fn find_profile_dir(out_dir: &Path) -> Option<PathBuf> {
    out_dir
        .ancestors()
        .find(|p| p.file_name().and_then(|n| n.to_str()) == Some("build"))
        .and_then(|build_dir| build_dir.parent())
        .map(Path::to_path_buf)
}

/// On `x86_64-pc-windows-gnullvm` with self-contained linking, `webview2-com-sys` requests
/// `-ladvapi32` even though `WebView2Loader.dll` is linked dynamically and `windows` uses `raw-dylib`.
/// Creating an empty `libadvapi32.a` archive satisfies `rust-lld` without needing external MinGW libs.
fn ensure_gnu_advapi32_stub(out_dir: &Path) {
    let stub_path = out_dir.join("libadvapi32.a");
    if !stub_path.is_file() {
        if let Some(llvm_ar) = find_llvm_ar() {
            let _ = Command::new(llvm_ar).arg("rcs").arg(&stub_path).status();
        } else {
            let _ = fs::write(&stub_path, b"!<arch>\n");
        }
    }
    if stub_path.is_file() {
        println!("cargo:rustc-link-search=native={}", out_dir.display());
    }
}

fn find_llvm_ar() -> Option<PathBuf> {
    let rustc = env::var_os("RUSTC").map(PathBuf::from)?;
    let out = Command::new(rustc).args(["--print", "sysroot"]).output().ok()?;
    let sysroot = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let host = env::var("HOST").unwrap_or_else(|_| "x86_64-pc-windows-gnu".to_string());
    let candidate = PathBuf::from(sysroot)
        .join("lib")
        .join("rustlib")
        .join(host)
        .join("bin")
        .join("llvm-ar.exe");
    candidate.is_file().then_some(candidate)
}

fn find_webview2_loader_dll(profile_dir: &Path) -> Option<PathBuf> {
    let build_dir = profile_dir.join("build");
    let entries = fs::read_dir(build_dir).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with("webview2-com-sys-") {
            let candidate = entry.path().join("out").join("x64").join("WebView2Loader.dll");
            if candidate.is_file() {
                return Some(candidate);
            }
        } else if name_str == "webview2-com-sys" {
            if let Ok(hashes) = fs::read_dir(entry.path()) {
                for hash_dir in hashes.flatten() {
                    let candidate = hash_dir.path().join("out").join("x64").join("WebView2Loader.dll");
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            }
        }
    }
    None
}

fn find_in_cargo_registry() -> Option<PathBuf> {
    let cargo_home = env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join(".cargo")))?;
    let src_dir = cargo_home.join("registry").join("src");
    let registries = fs::read_dir(src_dir).ok()?;
    for reg in registries.flatten() {
        if let Ok(crates) = fs::read_dir(reg.path()) {
            for krate in crates.flatten() {
                if krate
                    .file_name()
                    .to_string_lossy()
                    .starts_with("webview2-com-sys-")
                {
                    let candidate = krate.path().join("x64").join("WebView2Loader.dll");
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            }
        }
    }
    None
}
