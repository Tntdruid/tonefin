//! Self-update: download the new exe from Tonefin's GitHub release next to the running one,
//! check its SHA-256 against the digest GitHub publishes, start it and quit. The new version
//! waits for the old one to exit and removes the old exe.
//!
//! The environment variables TONEFIN_WAIT_FOR_PID and TONEFIN_REPLACES are the same ones the
//! Electron versions set, so 0.6.x can update straight to this version.

use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter};

pub const DOWNLOAD_PREFIX: &str = "https://github.com/Tntdruid/tonefin/releases/download/";

#[derive(Deserialize)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: Option<u64>,
    pub sha256: Option<String>,
}

/// `Tonefin-<x>.<y>.<z>-portable.exe`, nothing else (no folders, no other programs).
pub fn valid_name(name: &str) -> bool {
    let Some(ver) = name.strip_prefix("Tonefin-").and_then(|r| r.strip_suffix("-portable.exe")) else {
        return false;
    };
    let parts: Vec<_> = ver.split('.').collect();
    parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

/// Only Tonefin's own GitHub releases, or the test server named in JMP_UPDATE_URL.
pub fn download_allowed(url: &str, test_server: Option<&str>) -> bool {
    url.starts_with(DOWNLOAD_PREFIX) || test_server.is_some_and(|origin| !origin.is_empty() && url.starts_with(origin))
}

pub fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

fn test_server_origin() -> Option<String> {
    let u = std::env::var("JMP_UPDATE_URL").ok()?;
    let rest = u.split_once("://")?;
    let host = rest.1.split('/').next()?;
    Some(format!("{}://{}/", rest.0, host))
}

/// Downloads and verifies the asset. Returns the path of the new exe; leaves nothing behind on failure.
pub async fn download(app: &AppHandle, asset: Asset) -> Result<PathBuf, String> {
    let expected = asset.sha256.as_deref().map(str::to_ascii_lowercase).ok_or("E_UPDATE_NO_CHECKSUM")?;
    if !valid_name(&asset.name) || !download_allowed(&asset.url, test_server_origin().as_deref()) {
        return Err("E_UPDATE_NO_ASSET".into());
    }
    let dir = std::env::current_exe().map_err(|e| e.to_string())?.parent().ok_or("no exe folder")?.to_path_buf();
    let final_path = dir.join(&asset.name);
    let part = dir.join(format!("{}.part", asset.name));

    let client = tauri_plugin_http::reqwest::Client::builder()
        .user_agent("Tonefin")
        .build()
        .map_err(|_| "E_UPDATE_DOWNLOAD")?;
    let mut res = client.get(&asset.url).send().await.map_err(|_| "E_UPDATE_DOWNLOAD")?;
    if !res.status().is_success() {
        return Err(format!("E_UPDATE_DOWNLOAD {}", res.status().as_u16()));
    }
    let total = res.content_length().or(asset.size).unwrap_or(0);
    let mut file = fs::File::create(&part).map_err(|_| "E_UPDATE_DOWNLOAD")?;
    let mut hasher = Sha256::new();
    let mut got: u64 = 0;
    let mut last_pct = u64::MAX;
    let result: Result<(), String> = async {
        while let Some(chunk) = res.chunk().await.map_err(|_| "E_UPDATE_DOWNLOAD".to_string())? {
            hasher.update(&chunk);
            file.write_all(&chunk).map_err(|_| "E_UPDATE_DOWNLOAD".to_string())?;
            got += chunk.len() as u64;
            let pct = if total > 0 { got * 100 / total } else { 0 };
            if pct != last_pct {
                last_pct = pct;
                let _ = app.emit("update-progress", pct);
            }
        }
        Ok(())
    }
    .await;
    drop(file);
    let hash: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
    let size_ok = asset.size.map_or(true, |s| s == got);
    if let Err(e) = result {
        let _ = fs::remove_file(&part);
        return Err(e);
    }
    if !size_ok || hash != expected {
        let _ = fs::remove_file(&part);
        return Err("E_UPDATE_CHECKSUM".into());
    }
    let _ = fs::remove_file(&final_path);
    fs::rename(&part, &final_path).map_err(|_| "E_UPDATE_DOWNLOAD")?;
    Ok(final_path)
}

/// Starts the new exe (telling it which process to wait for and which file it replaces) and quits.
pub fn restart_into(app: &AppHandle, file: &Path) -> Result<(), String> {
    let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if !valid_name(name) || !file.is_file() {
        return Err("E_UPDATE_NO_ASSET".into());
    }
    let current = std::env::current_exe().map_err(|e| e.to_string())?;
    // The Electron versions ran behind a launcher (PORTABLE_EXECUTABLE_FILE): that is the file to replace.
    let replaces = std::env::var("PORTABLE_EXECUTABLE_FILE").map(PathBuf::from).unwrap_or(current);
    let mut cmd = std::process::Command::new(file);
    cmd.current_dir(file.parent().unwrap_or(Path::new(".")))
        .env("TONEFIN_WAIT_FOR_PID", std::process::id().to_string())
        .env("TONEFIN_REPLACES", &replaces);
    for (k, _) in std::env::vars() {
        if k.starts_with("PORTABLE_EXECUTABLE") {
            cmd.env_remove(k);
        }
    }
    cmd.spawn().map_err(|e| format!("E_UPDATE_DOWNLOAD {e}"))?;
    app.exit(0);
    Ok(())
}

/// Blocks until the old version has exited (or 20 s have passed). Runs before the single-instance check.
pub fn wait_for_old_version() {
    let Some(pid) = std::env::var("TONEFIN_WAIT_FOR_PID").ok().and_then(|p| p.parse::<u32>().ok()) else { return };
    #[cfg(windows)]
    unsafe {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
        if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            WaitForSingleObject(h, 20_000);
            let _ = CloseHandle(h);
        }
    }
}

/// Removes the exe this version replaced, retrying while Windows still holds it open.
pub fn remove_replaced(log: impl Fn(&str) + Send + 'static) {
    let Ok(old) = std::env::var("TONEFIN_REPLACES") else { return };
    let old = PathBuf::from(old);
    let current = std::env::current_exe().ok();
    let name_ok = old.file_name().and_then(|n| n.to_str()).is_some_and(valid_name);
    if !name_ok || current.as_deref() == Some(old.as_path()) {
        return;
    }
    std::thread::spawn(move || {
        for _ in 0..40 {
            if !old.exists() || fs::remove_file(&old).is_ok() {
                log(&format!("removed the old version {}", old.display()));
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        log(&format!("could not remove the old version {}", old.display()));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_tonefin_exe_names_are_accepted() {
        assert!(valid_name("Tonefin-0.7.0-portable.exe"));
        assert!(valid_name("Tonefin-10.20.300-portable.exe"));
        assert!(!valid_name("Tonefin-0.7-portable.exe"));
        assert!(!valid_name("Tonefin-0.7.0-portable.exe.bat"));
        assert!(!valid_name("..\\Tonefin-0.7.0-portable.exe"));
        assert!(!valid_name("evil.exe"));
        assert!(!valid_name("Tonefin-0.7.a-portable.exe"));
    }

    #[test]
    fn downloads_only_come_from_tonefin_releases() {
        assert!(download_allowed("https://github.com/Tntdruid/tonefin/releases/download/v1.0.0/Tonefin-1.0.0-portable.exe", None));
        assert!(!download_allowed("https://github.com/someone/else/releases/download/v1/x.exe", None));
        assert!(!download_allowed("https://evil.example/Tonefin-1.0.0-portable.exe", None));
        assert!(download_allowed("http://localhost:8097/__asset", Some("http://localhost:8097/")));
        assert!(!download_allowed("http://localhost:8097/__asset", Some("")));
    }

    #[test]
    fn sha256_matches_known_value() {
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
