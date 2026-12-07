// Tonefin, Tauri shell.
//
// The app is web code (dist-web): reporting to Jellyfin, the player and DLNA control run in the
// webview (src/tauri/bridge.js) and use Tauri's plugins for HTTP and links. Native code here:
// where data lives (next to the exe), the access token in Windows Credential Manager, the network
// search for players, taskbar buttons and self-update.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod data;
mod ssdp;
#[cfg(windows)]
mod thumbar;
mod update;

use serde::Serialize;
use std::time::Duration;
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

const SECRET_SERVICE: &str = "Tonefin";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EnvConfig {
    update_url: Option<String>,
    extra_renderers: Vec<String>,
}

/// Test settings (a fake GitHub release, extra fake network players).
#[tauri::command]
fn env_config() -> EnvConfig {
    EnvConfig {
        update_url: std::env::var("JMP_UPDATE_URL").ok().filter(|s| !s.is_empty()),
        extra_renderers: std::env::var("JMP_EXTRA_RENDERERS")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect(),
    }
}

/// The PC's name as Windows shows it (e.g. "Christian-PC"; COMPUTERNAME is upper case).
#[tauri::command]
fn device_name() -> String {
    #[cfg(windows)]
    unsafe {
        use windows::core::PWSTR;
        use windows::Win32::System::SystemInformation::{ComputerNameDnsHostname, GetComputerNameExW};
        let mut buf = [0u16; 256];
        let mut len = buf.len() as u32;
        if GetComputerNameExW(ComputerNameDnsHostname, Some(PWSTR(buf.as_mut_ptr())), &mut len).is_ok() && len > 0 {
            return String::from_utf16_lossy(&buf[..len as usize]);
        }
    }
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows".into())
}

#[tauri::command]
fn settings_read() -> String {
    std::fs::read_to_string(data::settings_path()).unwrap_or_default()
}

#[tauri::command]
fn settings_write(json: String) -> Result<(), String> {
    serde_json::from_str::<serde_json::Value>(&json).map_err(|e| e.to_string())?;
    data::write_atomic(&data::settings_path(), &json).map_err(|e| e.to_string())
}

#[tauri::command]
fn log_line(line: String) {
    data::log_line(&line);
}

#[tauri::command]
fn log_path() -> String {
    data::log_path().to_string_lossy().into_owned()
}

fn secret_entry(key: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(SECRET_SERVICE, key).map_err(|e| e.to_string())
}

#[tauri::command]
fn secret_get(key: String) -> Result<Option<String>, String> {
    match secret_entry(&key)?.get_password() {
        Ok(v) => Ok(Some(v)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
fn secret_set(key: String, token: String) -> Result<(), String> {
    secret_entry(&key)?.set_password(&token).map_err(|e| e.to_string())
}

#[tauri::command]
fn secret_delete(key: String) -> Result<(), String> {
    match secret_entry(&key)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
async fn ssdp_search(timeout_ms: u64) -> Vec<String> {
    let t = Duration::from_millis(timeout_ms.clamp(500, 10_000));
    tauri::async_runtime::spawn_blocking(move || ssdp::search(t)).await.unwrap_or_default()
}

#[tauri::command]
fn thumbar_set(app: tauri::AppHandle, state: serde_json::Value) {
    #[cfg(windows)]
    if let Ok(s) = serde_json::from_value::<thumbar::ThumbState>(state) {
        thumbar::set(&app, s);
    }
    #[cfg(not(windows))]
    let _ = (app, state);
}

#[tauri::command]
async fn update_download(app: tauri::AppHandle, asset: update::Asset) -> Result<String, String> {
    update::download(&app, asset).await.map(|p| p.to_string_lossy().into_owned())
}

#[tauri::command]
fn update_restart(app: tauri::AppHandle, file: String) -> Result<(), String> {
    update::restart_into(&app, std::path::Path::new(&file))
}

fn main() {
    // After a self-update: let the old version finish exiting before we take over.
    update::wait_for_old_version();

    let data = data::data_dir();
    data::remove_electron_leftovers(&data);
    let webview_data = data::webview_dir(&data);
    let trimmed = data::trim_webview_cache(&webview_data);

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_http::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            env_config,
            device_name,
            settings_read,
            settings_write,
            log_line,
            log_path,
            secret_get,
            secret_set,
            secret_delete,
            ssdp_search,
            thumbar_set,
            update_download,
            update_restart
        ])
        .setup(move |app| {
            if let Some(bytes) = trimmed {
                data::log_line(&format!("emptied the WebView2 cache ({} MB)", bytes / 1_048_576));
            }
            // Default WebView2 arguments from Tauri, plus: cap the disk cache (songs would fill it),
            // allow playback without a click (queue restored at start), and a debug port for tests.
            let mut args = String::from(
                "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --disk-cache-size=52428800 --autoplay-policy=no-user-gesture-required",
            );
            if let Ok(port) = std::env::var("TONEFIN_DEBUG_PORT") {
                args.push_str(&format!(" --remote-debugging-port={port}"));
            }
            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("Tonefin")
                .inner_size(1280.0, 820.0)
                .min_inner_size(820.0, 560.0)
                .decorations(false)
                .background_color(tauri::window::Color(0x14, 0x16, 0x1c, 0xff))
                .data_directory(webview_data.clone())
                .additional_browser_args(&args)
                .background_throttling(tauri::utils::config::BackgroundThrottlingPolicy::Disabled)
                .build()?;
            #[cfg(windows)]
            thumbar::init(app.handle(), &window);
            let _ = window;
            update::remove_replaced(|msg| data::log_line(&format!("{} {msg}", now_iso())));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Tonefin");
}

/// UTC time as ISO 8601 for log lines written from Rust, like the page's own (new Date().toISOString()).
fn now_iso() -> String {
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
    iso_from_millis(ms)
}

fn iso_from_millis(ms: i64) -> String {
    let (days, rem) = (ms.div_euclid(86_400_000), ms.rem_euclid(86_400_000));
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z", rem / 3_600_000, rem / 60_000 % 60, rem / 1000 % 60, rem % 1000)
}

#[cfg(test)]
mod tests {
    #[test]
    fn iso_times_match_javascript() {
        assert_eq!(super::iso_from_millis(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(super::iso_from_millis(1_796_625_168_123), "2026-12-07T06:32:48.123Z");
        assert_eq!(super::iso_from_millis(951_782_400_000), "2000-02-29T00:00:00.000Z");
    }
}
