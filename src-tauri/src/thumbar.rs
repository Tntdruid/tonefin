//! Previous / play-pause / next buttons on the taskbar thumbnail (Windows ITaskbarList3).
//! Clicks arrive as WM_COMMAND on the window; they are sent to the page as the `media-command` event.

use serde::Deserialize;
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::{
    DefSubclassProc, ITaskbarList3, SetWindowSubclass, TaskbarList, THBF_DISABLED, THBF_ENABLED, THBN_CLICKED, THB_FLAGS,
    THB_ICON, THB_TOOLTIP, THUMBBUTTON,
};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconFromResourceEx, HICON, LR_DEFAULTCOLOR, WM_COMMAND};

const IDS: [u32; 3] = [1001, 1002, 1003];
const PREV: &[u8] = include_bytes!("../../assets/thumb-prev@2x.png");
const PLAY: &[u8] = include_bytes!("../../assets/thumb-play@2x.png");
const PAUSE: &[u8] = include_bytes!("../../assets/thumb-pause@2x.png");
const NEXT: &[u8] = include_bytes!("../../assets/thumb-next@2x.png");

#[derive(Deserialize, Default, Clone)]
pub struct Labels {
    pub prev: String,
    pub play: String,
    pub pause: String,
    pub next: String,
}

#[derive(Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ThumbState {
    pub has_track: bool,
    pub playing: bool,
    pub labels: Labels,
}

struct Bar {
    hwnd: isize,
    added: bool,
    icons: [isize; 4], // prev, play, pause, next
}

static APP: OnceLock<AppHandle> = OnceLock::new();
static BAR: Mutex<Option<Bar>> = Mutex::new(None);

fn icon(png: &[u8]) -> isize {
    unsafe { CreateIconFromResourceEx(png, true, 0x0003_0000, 32, 32, LR_DEFAULTCOLOR).map(|h| h.0 as isize).unwrap_or(0) }
}

unsafe extern "system" fn subclass(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, _data: usize) -> LRESULT {
    if msg == WM_COMMAND && ((wparam.0 >> 16) & 0xffff) as u32 == THBN_CLICKED {
        let cmd = match (wparam.0 & 0xffff) as u32 {
            1001 => Some("prev"),
            1002 => Some("toggle"),
            1003 => Some("next"),
            _ => None,
        };
        if let (Some(cmd), Some(app)) = (cmd, APP.get()) {
            let _ = app.emit("media-command", cmd);
        }
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}

/// Hooks the window so button clicks reach us. Call once, on the main thread, after the window exists.
pub fn init(app: &AppHandle, window: &WebviewWindow) {
    let _ = APP.set(app.clone());
    let Ok(hwnd) = window.hwnd() else { return };
    let hwnd = hwnd.0 as isize;
    unsafe {
        let _ = SetWindowSubclass(HWND(hwnd as _), Some(subclass), 1, 0);
    }
    *BAR.lock().unwrap() = Some(Bar { hwnd, added: false, icons: [icon(PREV), icon(PLAY), icon(PAUSE), icon(NEXT)] });
}

fn tip(text: &str) -> [u16; 260] {
    let mut out = [0u16; 260];
    for (i, c) in text.encode_utf16().take(259).enumerate() {
        out[i] = c;
    }
    out
}

fn apply(state: &ThumbState) -> windows::core::Result<()> {
    let mut guard = BAR.lock().unwrap();
    let Some(bar) = guard.as_mut() else { return Ok(()) };
    let flags = if state.has_track { THBF_ENABLED } else { THBF_DISABLED };
    let l = &state.labels;
    let play_icon = if state.playing { bar.icons[2] } else { bar.icons[1] };
    let play_tip = if state.playing { &l.pause } else { &l.play };
    let make = |id: u32, icon: isize, text: &str| THUMBBUTTON {
        dwMask: THB_ICON | THB_TOOLTIP | THB_FLAGS,
        iId: id,
        iBitmap: 0,
        hIcon: HICON(icon as _),
        szTip: tip(text),
        dwFlags: flags,
    };
    let buttons = [make(IDS[0], bar.icons[0], &l.prev), make(IDS[1], play_icon, play_tip), make(IDS[2], bar.icons[3], &l.next)];
    unsafe {
        let taskbar: ITaskbarList3 = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER)?;
        taskbar.HrInit()?;
        let hwnd = HWND(bar.hwnd as _);
        if bar.added {
            taskbar.ThumbBarUpdateButtons(hwnd, &buttons)?;
        } else {
            taskbar.ThumbBarAddButtons(hwnd, &buttons)?;
            bar.added = true;
        }
    }
    Ok(())
}

/// Shows the current state (enabled, play or pause icon, tooltips in the app's language).
pub fn set(app: &AppHandle, state: ThumbState) {
    let _ = app.clone().run_on_main_thread(move || {
        let _ = apply(&state);
    });
    let _ = app.get_webview_window("main");
}
