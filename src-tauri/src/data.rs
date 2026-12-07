//! Where Tonefin keeps its things: a `Tonefin-data` folder next to the exe (portable), or
//! %APPDATA%\Tonefin when that folder can't be written to. Settings, the log and WebView2's
//! own data (cache, local storage) all live there.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

const LOG_MAX: u64 = 1024 * 1024;
const CACHE_MAX: u64 = 100 * 1024 * 1024;

/// Chromium files and folders the Electron versions (up to 0.6) left in Tonefin-data.
const ELECTRON_LEFTOVERS: &[&str] = &[
    "Cache", "Code Cache", "GPUCache", "DawnGraphiteCache", "DawnWebGPUCache", "GrShaderCache", "ShaderCache",
    "GPUPersistentCache", "blob_storage", "Session Storage", "Local Storage", "Network", "Shared Dictionary",
    "Extension State", "DIPS", "DIPS-wal", "Local State", "Preferences", "lockfile", "DevToolsActivePort",
    "declarative_performance_observer.db", "declarative_performance_observer.db-journal",
];

fn writable(dir: &Path) -> bool {
    if fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(".write-test");
    let ok = fs::write(&probe, b"").is_ok();
    let _ = fs::remove_file(&probe);
    ok
}

/// The data folder, created if needed.
pub fn data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("JMP_DATA_DIR") {
        let p = PathBuf::from(dir);
        let _ = fs::create_dir_all(&p);
        return p;
    }
    if let Some(exe_dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
        let p = exe_dir.join("Tonefin-data");
        if writable(&p) {
            return p;
        }
    }
    let p = PathBuf::from(std::env::var("APPDATA").unwrap_or_else(|_| ".".into())).join("Tonefin");
    let _ = fs::create_dir_all(&p);
    p
}

/// WebView2's data folder inside the data folder.
pub fn webview_dir(data: &Path) -> PathBuf {
    data.join("WebView2")
}

/// Removes what the Electron versions left behind (keeps settings.json and the log).
pub fn remove_electron_leftovers(data: &Path) {
    if !data.join("Local State").exists() {
        return;
    }
    for name in ELECTRON_LEFTOVERS {
        let p = data.join(name);
        let _ = if p.is_dir() { fs::remove_dir_all(&p) } else { fs::remove_file(&p) };
    }
}

fn dir_size(p: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(p) else { return 0 };
    entries
        .flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => dir_size(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

/// WebView2 caches what it loads, songs included. Empty its cache before start when it grew too big.
pub fn trim_webview_cache(webview: &Path) -> Option<u64> {
    let mut emptied = None;
    for sub in ["EBWebView/Default/Cache", "EBWebView/Default/Code Cache"] {
        let p = webview.join(sub);
        let size = dir_size(&p);
        if size > CACHE_MAX {
            let _ = fs::remove_dir_all(&p);
            emptied = Some(emptied.unwrap_or(0) + size);
        }
    }
    emptied
}

pub fn settings_path() -> PathBuf {
    data_dir().join("settings.json")
}

pub fn log_path() -> PathBuf {
    data_dir().join("player.log")
}

/// Appends a line to player.log, keeping one older file when it passes 1 MB.
pub fn log_line(line: &str) {
    let path = log_path();
    if fs::metadata(&path).map(|m| m.len() > LOG_MAX).unwrap_or(false) {
        let _ = fs::rename(&path, path.with_extension("log.old"));
    }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{line}");
    }
}

/// Writes a file atomically (write to .tmp, then rename).
pub fn write_atomic(path: &Path, data: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, data)?;
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("tonefin-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn electron_leftovers_go_but_settings_and_log_stay() {
        let d = tmp("leftovers");
        for f in ["Local State", "Preferences", "settings.json", "player.log"] {
            fs::write(d.join(f), "x").unwrap();
        }
        fs::create_dir_all(d.join("Cache/Cache_Data")).unwrap();
        fs::write(d.join("Cache/Cache_Data/f"), "x").unwrap();
        remove_electron_leftovers(&d);
        let mut left: Vec<_> = fs::read_dir(&d).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(left, vec!["player.log", "settings.json"]);
    }

    #[test]
    fn nothing_is_removed_without_electron_data() {
        let d = tmp("noelectron");
        fs::write(d.join("Preferences"), "mine").unwrap();
        remove_electron_leftovers(&d);
        assert!(d.join("Preferences").exists());
    }

    #[test]
    fn a_big_webview_cache_is_emptied() {
        let d = tmp("cache");
        let cache = d.join("EBWebView/Default/Cache");
        fs::create_dir_all(&cache).unwrap();
        fs::write(cache.join("big"), vec![0u8; (CACHE_MAX + 1) as usize]).unwrap();
        assert!(trim_webview_cache(&d).is_some());
        assert!(!cache.exists());
        assert!(trim_webview_cache(&d).is_none());
    }
}
