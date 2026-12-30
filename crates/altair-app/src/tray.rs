use altair_core::WindowModeState;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

/// Events emitted by the Windows System Tray icon back into `AltairApp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayEvent {
    ShowWindow,
    OpenUpdates,
    OpenQueue,
    OpenRoute(crate::notifications::NotificationTarget),
    OpenApp { id: String, source: Option<String> },
    CheckUpdates,
    UpdateAll,
    QuitApp,
}

/// Visual status indicator rendered as a colored dot badge on the System Tray icon (UniGetUI-style).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrayBadgeStatus {
    #[default]
    Idle,
    UpdatesAvailable(usize),
    Updating {
        active: usize,
    },
    Paused,
    Error(usize),
}

impl TrayBadgeStatus {
    /// Returns the RGB badge circle color `(r, g, b)` for active statuses, or `None` when idle.
    pub const fn badge_rgb(self) -> Option<(u8, u8, u8)> {
        match self {
            Self::Idle => None,
            Self::UpdatesAvailable(_) => Some((14, 165, 233)), // Sky blue
            Self::Updating { .. } => Some((99, 102, 241)),     // Indigo
            Self::Paused => Some((245, 158, 11)),              // Amber
            Self::Error(_) => Some((239, 68, 68)),             // Crimson red
        }
    }

    pub fn tooltip_text(self, is_debug: bool) -> String {
        let base = if is_debug {
            "Altair App Store [DEV]"
        } else {
            "Altair App Store"
        };
        match self {
            Self::Idle => format!("{base} — Up to date"),
            Self::UpdatesAvailable(n) => format!("{base} — {n} update(s) available"),
            Self::Updating { active } => format!("{base} — Processing {active} task(s)..."),
            Self::Paused => format!("{base} — Auto-updates paused"),
            Self::Error(n) => format!("{base} — {n} failed task(s)"),
        }
    }

    pub const fn available_updates(self) -> usize {
        match self {
            Self::UpdatesAvailable(n) => n,
            _ => 0,
        }
    }
}

#[derive(Debug, Clone)]
enum TrayOutMsg {
    Balloon {
        title: String,
        message: String,
    },
    Status {
        status: TrayBadgeStatus,
        show_badge: bool,
    },
}

/// Renders a 32x32 RGBA tray icon buffer, optionally compositing a crisp anti-aliased status dot.
pub fn composite_tray_icon_rgba(
    base_rgba: &[u8; 32 * 32 * 4],
    badge_rgb: Option<(u8, u8, u8)>,
) -> [u8; 32 * 32 * 4] {
    let mut out = *base_rgba;
    let Some((br, bg, bb)) = badge_rgb else {
        return out;
    };

    let cx = 23.5_f32;
    let cy = 23.5_f32;
    let inner_r = 6.0_f32;
    let rim_r = 8.0_f32;

    for y in 14..32 {
        for x in 14..32 {
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist > rim_r + 0.7 {
                continue;
            }
            let idx = (y * 32 + x) * 4;
            let (sr, sg, sb, sa) = if dist <= inner_r {
                (br, bg, bb, 255.0_f32)
            } else if dist <= rim_r {
                (14_u8, 16_u8, 24_u8, 245.0_f32)
            } else {
                let fade = (1.0 - (dist - rim_r) / 0.7).clamp(0.0, 1.0);
                (14_u8, 16_u8, 24_u8, 245.0_f32 * fade)
            };
            let alpha = sa / 255.0;
            let inv = 1.0 - alpha;
            out[idx] = (sr as f32 * alpha + out[idx] as f32 * inv).round() as u8;
            out[idx + 1] = (sg as f32 * alpha + out[idx + 1] as f32 * inv).round() as u8;
            out[idx + 2] = (sb as f32 * alpha + out[idx + 2] as f32 * inv).round() as u8;
            out[idx + 3] = (sa + out[idx + 3] as f32 * inv).clamp(0.0, 255.0).round() as u8;
        }
    }
    out
}

/// Thread-safe handle to the background Windows System Tray helper thread.
#[derive(Clone)]
pub struct TrayController {
    tray_hwnd: Arc<AtomicIsize>,
    out_queue: Arc<Mutex<VecDeque<TrayOutMsg>>>,
}

impl TrayController {
    /// Spawns the Windows System Tray icon & menu loop, returning controller + event stream.
    pub fn spawn() -> (Self, mpsc::UnboundedReceiver<TrayEvent>) {
        let (tx, rx) = mpsc::unbounded_channel();
        let tray_hwnd = Arc::new(AtomicIsize::new(0));
        let out_queue = Arc::new(Mutex::new(VecDeque::new()));

        let hwnd_ref = tray_hwnd.clone();
        let q_ref = out_queue.clone();

        #[cfg(windows)]
        {
            let _ = std::thread::Builder::new()
                .name("altair-tray".to_string())
                .spawn(move || win32::run_tray_loop(hwnd_ref, q_ref, tx));
        }

        #[cfg(not(windows))]
        {
            let _ = (hwnd_ref, q_ref, tx);
        }

        (
            Self {
                tray_hwnd,
                out_queue,
            },
            rx,
        )
    }

    /// Displays a native Windows desktop balloon/toast notification from the tray icon.
    pub fn show_notification(&self, title: &str, message: &str) {
        if let Ok(mut q) = self.out_queue.lock() {
            q.push_back(TrayOutMsg::Balloon {
                title: title.to_string(),
                message: message.to_string(),
            });
        }
        #[cfg(windows)]
        win32::post_flush(self.tray_hwnd.load(Ordering::Relaxed));
    }

    /// Updates the dynamic tray color status dot and hover tooltip cleanly.
    pub fn set_status(&self, status: TrayBadgeStatus, show_badge: bool) {
        if let Ok(mut q) = self.out_queue.lock() {
            q.push_back(TrayOutMsg::Status { status, show_badge });
        }
        #[cfg(windows)]
        win32::post_flush(self.tray_hwnd.load(Ordering::Relaxed));
    }

    /// Removes the tray icon and exits the tray helper thread.
    pub fn shutdown(&self) {
        #[cfg(windows)]
        win32::post_close(self.tray_hwnd.load(Ordering::Relaxed));
    }
}

/// Extracts the Win32 `HWND` numeric value from a GPUI `Window`.
pub fn hwnd_from_window(window: &gpui_kit::Window) -> Option<isize> {
    let handle = <gpui_kit::Window as HasWindowHandle>::window_handle(window).ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

/// Hides the main Altair window into the system tray.
#[cfg(windows)]
pub fn hide_main_window(hwnd_val: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, ShowWindow};

    if hwnd_val != 0 {
        let hwnd = HWND(hwnd_val as *mut core::ffi::c_void);
        // SAFETY: Valid HWND belonging to the current process's main GPUI window.
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }
}

#[cfg(not(windows))]
pub fn hide_main_window(_hwnd_val: isize) {}

/// Restores and foregrounds the main Altair window from the system tray while preserving
/// its saved presentation mode (`Windowed` vs. `Maximized` / `Fullscreen`).
#[cfg(windows)]
pub fn restore_main_window(hwnd_val: isize, mode: WindowModeState) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, SW_RESTORE,
        SW_SHOW, SW_SHOWMAXIMIZED, SetForegroundWindow, ShowWindow,
    };

    if hwnd_val != 0 {
        let hwnd = HWND(hwnd_val as *mut core::ffi::c_void);
        // SAFETY: Valid HWND belonging to the current process's main GPUI window.
        unsafe {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            } else if mode == WindowModeState::Maximized {
                let _ = ShowWindow(hwnd, SW_SHOWMAXIMIZED);
            } else {
                let _ = ShowWindow(hwnd, SW_SHOW);
            }
            let fg = GetForegroundWindow();
            let cur_tid = GetCurrentThreadId();
            let fg_tid = if !fg.is_invalid() {
                GetWindowThreadProcessId(fg, None)
            } else {
                0
            };
            let attached = fg_tid != 0
                && fg_tid != cur_tid
                && AttachThreadInput(fg_tid, cur_tid, true).as_bool();
            let _ = BringWindowToTop(hwnd);
            let _ = SetForegroundWindow(hwnd);
            if attached {
                let _ = AttachThreadInput(fg_tid, cur_tid, false);
            }
        }
    }
}

#[cfg(not(windows))]
pub fn restore_main_window(_hwnd_val: isize, _mode: WindowModeState) {}

/// Returns `true` when the main Altair window is currently visible and not taskbar-minimized.
#[cfg(windows)]
pub fn is_window_visible_and_not_iconic(hwnd_val: isize) -> bool {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindowVisible};

    if hwnd_val == 0 {
        return false;
    }
    let hwnd = HWND(hwnd_val as *mut core::ffi::c_void);
    // SAFETY: Valid HWND handle belonging to this process's main window.
    unsafe { IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() }
}

#[cfg(not(windows))]
pub fn is_window_visible_and_not_iconic(_hwnd_val: isize) -> bool {
    false
}

/// Returns `true` when the main Altair window is currently visible, non-minimized, and focused in the foreground.
#[cfg(windows)]
pub fn is_window_open_and_foreground(hwnd_val: isize) -> bool {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, IsIconic, IsWindowVisible};

    if hwnd_val == 0 {
        return false;
    }
    let hwnd = HWND(hwnd_val as *mut core::ffi::c_void);
    // SAFETY: Valid HWND handle belonging to this process's main window.
    unsafe {
        IsWindowVisible(hwnd).as_bool()
            && !IsIconic(hwnd).as_bool()
            && GetForegroundWindow() == hwnd
    }
}

#[cfg(not(windows))]
pub fn is_window_open_and_foreground(_hwnd_val: isize) -> bool {
    false
}

#[cfg(windows)]
mod win32 {
    use super::{TrayBadgeStatus, TrayEvent, TrayOutMsg, composite_tray_icon_rgba};
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::{Arc, Mutex};
    use tokio::sync::mpsc::UnboundedSender;
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
        DeleteObject, HGDIOBJ,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Shell::{
        NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE, NIM_MODIFY,
        NIN_BALLOONUSERCLICK, NIN_SELECT, NOTIFYICONDATAW, Shell_NotifyIconW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, ChangeWindowMessageFilterEx, CreateIconIndirect, CreatePopupMenu,
        CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW,
        GetCursorPos, GetMessageW, HICON, ICONINFO, IDI_APPLICATION, IMAGE_ICON, LR_DEFAULTCOLOR,
        LR_SHARED, LoadIconW, LoadImageW, MF_SEPARATOR, MF_STRING, MSG, MSGFLT_ALLOW, PostMessageW,
        PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SetForegroundWindow,
        TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, WM_APP,
        WM_CLOSE, WM_CONTEXTMENU, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP,
        WNDCLASSEXW, WS_EX_TOOLWINDOW, WS_OVERLAPPED,
    };
    use windows::core::PCWSTR;

    const WM_TRAY_CALLBACK: u32 = WM_APP + 100;
    const WM_TRAY_FLUSH: u32 = WM_APP + 201;

    const CMD_SHOW: usize = 1001;
    const CMD_CHECK_UPDATES: usize = 1002;
    const CMD_UPDATE_ALL: usize = 1004;
    const CMD_QUIT: usize = 1003;

    struct TrayWinState {
        hwnd: HWND,
        nid: NOTIFYICONDATAW,
        base_hicon: HICON,
        custom_hicon: Option<HICON>,
        base_rgba: Option<[u8; 32 * 32 * 4]>,
        last_status: TrayBadgeStatus,
        last_show_badge: bool,
        tx: UnboundedSender<TrayEvent>,
        out_queue: Arc<Mutex<VecDeque<TrayOutMsg>>>,
        taskbar_created_msg: u32,
        show_window_msg: u32,
    }

    thread_local! {
        static TRAY_STATE: RefCell<Option<TrayWinState>> = const { RefCell::new(None) };
    }

    pub fn post_flush(hwnd_val: isize) {
        if hwnd_val != 0 {
            let hwnd = HWND(hwnd_val as *mut core::ffi::c_void);
            // SAFETY: Thread-safe PostMessageW to the tray window HWND.
            unsafe {
                let _ = PostMessageW(Some(hwnd), WM_TRAY_FLUSH, WPARAM(0), LPARAM(0));
            }
        }
    }

    pub fn post_close(hwnd_val: isize) {
        if hwnd_val != 0 {
            let hwnd = HWND(hwnd_val as *mut core::ffi::c_void);
            // SAFETY: Thread-safe PostMessageW asking the tray thread to shut down cleanly.
            unsafe {
                let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }

    fn utf16_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn copy_utf16_into(dst: &mut [u16], text: &str) {
        dst.fill(0);
        if dst.is_empty() {
            return;
        }
        let max_len = dst.len() - 1;
        for (i, ch) in text.encode_utf16().take(max_len).enumerate() {
            dst[i] = ch;
        }
    }

    fn decode_base_rgba_32() -> Option<[u8; 32 * 32 * 4]> {
        let png_bytes = if cfg!(debug_assertions) {
            crate::ALTAIR_DEV_ICON_PNG
        } else {
            crate::ALTAIR_ICON_PNG
        };
        let dyn_img = image::load_from_memory(png_bytes).ok()?;
        let resized = dyn_img.resize_exact(32, 32, image::imageops::FilterType::Triangle);
        let raw = resized.to_rgba8().into_raw();
        let buf: [u8; 32 * 32 * 4] = raw.try_into().ok()?;
        Some(buf)
    }

    fn create_hicon_from_rgba(rgba: &[u8; 32 * 32 * 4]) -> Option<HICON> {
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: 32,
                biHeight: -32,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits_ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        // SAFETY: Valid BITMAPINFOHEADER for a 32x32 top-down 32bpp DIB section.
        unsafe {
            let Ok(hbm_color) =
                CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0)
            else {
                return None;
            };
            if !bits_ptr.is_null() {
                let dst = std::slice::from_raw_parts_mut(bits_ptr.cast::<u8>(), 32 * 32 * 4);
                for (chunk_src, chunk_dst) in rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(dst.as_chunks_mut::<4>().0.iter_mut())
                {
                    chunk_dst[0] = chunk_src[2];
                    chunk_dst[1] = chunk_src[1];
                    chunk_dst[2] = chunk_src[0];
                    chunk_dst[3] = chunk_src[3];
                }
            }
            let hbm_mask = CreateBitmap(32, 32, 1, 1, None);
            let info = ICONINFO {
                fIcon: true.into(),
                xHotspot: 0,
                yHotspot: 0,
                hbmMask: hbm_mask,
                hbmColor: hbm_color,
            };
            let icon = CreateIconIndirect(&info).ok();
            let _ = DeleteObject(HGDIOBJ(hbm_color.0));
            if !hbm_mask.is_invalid() {
                let _ = DeleteObject(HGDIOBJ(hbm_mask.0));
            }
            icon
        }
    }

    fn load_app_tray_icon(hinst: HINSTANCE) -> HICON {
        // SAFETY: Attempts to load resource icon #1 embedded by `winresource` in `build.rs`.
        unsafe {
            if let Ok(handle) = LoadImageW(
                Some(hinst),
                PCWSTR(std::ptr::without_provenance::<u16>(1)),
                IMAGE_ICON,
                16,
                16,
                LR_DEFAULTCOLOR | LR_SHARED,
            ) {
                return HICON(handle.0);
            }
            LoadIconW(None, IDI_APPLICATION).unwrap_or_default()
        }
    }

    pub fn run_tray_loop(
        hwnd_out: Arc<AtomicIsize>,
        out_queue: Arc<Mutex<VecDeque<TrayOutMsg>>>,
        tx: UnboundedSender<TrayEvent>,
    ) {
        // SAFETY: Standard Win32 hidden window & Shell_NotifyIconW message loop owned by this thread.
        unsafe {
            let hmodule = GetModuleHandleW(None).unwrap_or_default();
            let hinst = HINSTANCE::from(hmodule);
            let class_name = utf16_null(crate::single_instance::TRAY_WINDOW_CLASS_NAME);
            let window_title = utf16_null(crate::single_instance::TRAY_WINDOW_TITLE);
            let taskbar_msg_name = utf16_null("TaskbarCreated");
            let taskbar_created_msg = RegisterWindowMessageW(PCWSTR(taskbar_msg_name.as_ptr()));
            let show_msg_name = utf16_null(crate::single_instance::SHOW_WINDOW_MSG_NAME);
            let show_window_msg = RegisterWindowMessageW(PCWSTR(show_msg_name.as_ptr()));

            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(tray_wnd_proc),
                hInstance: hinst,
                lpszClassName: PCWSTR(class_name.as_ptr()),
                ..Default::default()
            };
            RegisterClassExW(&wc);

            let Ok(hwnd) = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                PCWSTR(class_name.as_ptr()),
                PCWSTR(window_title.as_ptr()),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(hinst),
                None,
            ) else {
                return;
            };

            hwnd_out.store(hwnd.0 as isize, Ordering::Relaxed);
            if show_window_msg != 0 {
                // Allow a standard-user secondary launch to signal an elevated primary instance.
                let _ = ChangeWindowMessageFilterEx(hwnd, show_window_msg, MSGFLT_ALLOW, None);
            }

            let base_hicon = load_app_tray_icon(hinst);
            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: 1,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: WM_TRAY_CALLBACK,
                hIcon: base_hicon,
                ..Default::default()
            };
            copy_utf16_into(
                &mut nid.szTip,
                if cfg!(debug_assertions) {
                    "Altair App Store [DEV]"
                } else {
                    "Altair App Store"
                },
            );

            let _ = Shell_NotifyIconW(NIM_ADD, &nid);

            TRAY_STATE.with(|slot| {
                *slot.borrow_mut() = Some(TrayWinState {
                    hwnd,
                    nid,
                    base_hicon,
                    custom_hicon: None,
                    base_rgba: decode_base_rgba_32(),
                    last_status: TrayBadgeStatus::Idle,
                    last_show_badge: true,
                    tx,
                    out_queue,
                    taskbar_created_msg,
                    show_window_msg,
                });
            });

            // Flush any queued tooltips/notifications posted before HWND initialization
            let _ = PostMessageW(Some(hwnd), WM_TRAY_FLUSH, WPARAM(0), LPARAM(0));

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            hwnd_out.store(0, Ordering::Relaxed);
            TRAY_STATE.with(|slot| {
                *slot.borrow_mut() = None;
            });
        }
    }

    unsafe extern "system" fn tray_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        enum Action {
            Unhandled,
            Handled,
            ShowMenu(HWND, UnboundedSender<TrayEvent>, usize),
            Flush,
            ReAdd(NOTIFYICONDATAW),
            Close(NOTIFYICONDATAW, Option<HICON>),
        }

        // Never hold a `RefCell` borrow across Win32 calls that can re-enter `tray_wnd_proc`
        // synchronously (e.g., `SetForegroundWindow`, `TrackPopupMenu`, `DestroyWindow`).
        let action = TRAY_STATE.with(|slot| {
            let Ok(guard) = slot.try_borrow() else {
                return Action::Unhandled;
            };
            let Some(state) = guard.as_ref() else {
                return Action::Unhandled;
            };

            if state.taskbar_created_msg != 0 && msg == state.taskbar_created_msg {
                return Action::ReAdd(state.nid);
            }
            if state.show_window_msg != 0 && msg == state.show_window_msg {
                use crate::notifications::{NotificationTarget, PENDING_URI_WPARAM};
                let ev = if wparam.0 == PENDING_URI_WPARAM {
                    match crate::single_instance::take_pending_uri_file()
                        .and_then(|uri| NotificationTarget::from_uri(&uri))
                    {
                        Some(NotificationTarget::App { id, source }) => {
                            TrayEvent::OpenApp { id, source }
                        }
                        Some(NotificationTarget::Updates) => TrayEvent::OpenUpdates,
                        Some(NotificationTarget::Queue) => TrayEvent::OpenQueue,
                        Some(NotificationTarget::Home) | None => TrayEvent::ShowWindow,
                        Some(route) => TrayEvent::OpenRoute(route),
                    }
                } else {
                    match NotificationTarget::from_wparam(wparam.0) {
                        NotificationTarget::Updates => TrayEvent::OpenUpdates,
                        NotificationTarget::Queue => TrayEvent::OpenQueue,
                        _ => TrayEvent::ShowWindow,
                    }
                };
                let _ = state.tx.send(ev);
                return Action::Handled;
            }

            match msg {
                WM_TRAY_CALLBACK => {
                    let event_id = (lparam.0 as u32) & 0xFFFF;
                    match event_id {
                        WM_LBUTTONUP | WM_LBUTTONDBLCLK | NIN_SELECT | NIN_BALLOONUSERCLICK => {
                            let _ = state.tx.send(TrayEvent::ShowWindow);
                            Action::Handled
                        }
                        WM_RBUTTONUP | WM_CONTEXTMENU => Action::ShowMenu(
                            state.hwnd,
                            state.tx.clone(),
                            state.last_status.available_updates(),
                        ),
                        _ => Action::Handled,
                    }
                }
                WM_TRAY_FLUSH => Action::Flush,
                WM_CLOSE => Action::Close(state.nid, state.custom_hicon),
                _ => Action::Unhandled,
            }
        });

        match action {
            Action::Handled => LRESULT(0),
            Action::Unhandled => {
                // SAFETY: Default Win32 message dispatch for unhandled window messages.
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
            Action::ShowMenu(menu_hwnd, tx, avail_updates) => {
                show_tray_menu(menu_hwnd, &tx, avail_updates);
                LRESULT(0)
            }
            Action::ReAdd(mut nid) => {
                nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
                // SAFETY: Re-registers tray icon when Explorer restarts.
                unsafe {
                    let _ = Shell_NotifyIconW(NIM_ADD, &nid);
                }
                LRESULT(0)
            }
            Action::Flush => {
                TRAY_STATE.with(|slot| {
                    if let Ok(mut guard) = slot.try_borrow_mut()
                        && let Some(state) = guard.as_mut()
                    {
                        flush_outgoing(state);
                    }
                });
                LRESULT(0)
            }
            Action::Close(nid, custom_icon) => {
                // SAFETY: Cleanly removes icon and closes the tray message loop outside RefCell borrow.
                unsafe {
                    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
                    if let Some(h) = custom_icon {
                        let _ = DestroyIcon(h);
                    }
                    let _ = DestroyWindow(hwnd);
                    PostQuitMessage(0);
                }
                LRESULT(0)
            }
        }
    }

    fn flush_outgoing(state: &mut TrayWinState) {
        let pending: Vec<TrayOutMsg> = {
            let Ok(mut q) = state.out_queue.lock() else {
                return;
            };
            q.drain(..).collect()
        };

        for item in pending {
            match item {
                TrayOutMsg::Balloon { title, message } => {
                    state.nid.uFlags = NIF_INFO;
                    state.nid.dwInfoFlags = NIIF_INFO;
                    copy_utf16_into(&mut state.nid.szInfoTitle, &title);
                    copy_utf16_into(&mut state.nid.szInfo, &message);
                    // SAFETY: Displays native Windows notification from the tray icon.
                    unsafe {
                        let _ = Shell_NotifyIconW(NIM_MODIFY, &state.nid);
                    }
                }
                TrayOutMsg::Status { status, show_badge } => {
                    if status == state.last_status && show_badge == state.last_show_badge {
                        continue;
                    }
                    state.last_status = status;
                    state.last_show_badge = show_badge;

                    let tip = status.tooltip_text(cfg!(debug_assertions));
                    copy_utf16_into(&mut state.nid.szTip, &tip);

                    let badge_rgb = if show_badge { status.badge_rgb() } else { None };
                    let mut flags = NIF_TIP;
                    if let Some(rgb) = badge_rgb
                        && let Some(base_rgba) = &state.base_rgba
                        && let Some(new_icon) =
                            create_hicon_from_rgba(&composite_tray_icon_rgba(base_rgba, Some(rgb)))
                    {
                        if let Some(old) = state.custom_hicon.replace(new_icon) {
                            // SAFETY: Old dynamically allocated HICON is no longer selected.
                            unsafe {
                                let _ = DestroyIcon(old);
                            }
                        }
                        state.nid.hIcon = new_icon;
                        flags |= NIF_ICON;
                    } else if state.custom_hicon.is_some() {
                        if let Some(old) = state.custom_hicon.take() {
                            // SAFETY: Reverting to base HICON cleanly destroys dynamic icon.
                            unsafe {
                                let _ = DestroyIcon(old);
                            }
                        }
                        state.nid.hIcon = state.base_hicon;
                        flags |= NIF_ICON;
                    }

                    state.nid.uFlags = flags;
                    // SAFETY: Updates icon and tooltip on valid thread-owned NOTIFYICONDATAW.
                    unsafe {
                        let _ = Shell_NotifyIconW(NIM_MODIFY, &state.nid);
                    }
                }
            }
        }
    }

    fn show_tray_menu(hwnd: HWND, tx: &UnboundedSender<TrayEvent>, avail_updates: usize) {
        // SAFETY: Standard Win32 context menu at cursor coordinates with KB135788 focus handling.
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return;
            };
            let lbl_show = utf16_null(if cfg!(debug_assertions) {
                "Open Altair App Store [DEV]"
            } else {
                "Open Altair App Store"
            });
            let lbl_upd = utf16_null("Check for Updates");
            let lbl_upd_all = utf16_null(&format!("Update All ({avail_updates})"));
            let lbl_quit = utf16_null(if cfg!(debug_assertions) {
                "Quit Altair [DEV]"
            } else {
                "Quit Altair"
            });

            let _ = AppendMenuW(menu, MF_STRING, CMD_SHOW, PCWSTR(lbl_show.as_ptr()));
            let _ = AppendMenuW(menu, MF_STRING, CMD_CHECK_UPDATES, PCWSTR(lbl_upd.as_ptr()));
            if avail_updates > 0 {
                let _ = AppendMenuW(
                    menu,
                    MF_STRING,
                    CMD_UPDATE_ALL,
                    PCWSTR(lbl_upd_all.as_ptr()),
                );
            }
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, MF_STRING, CMD_QUIT, PCWSTR(lbl_quit.as_ptr()));

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(hwnd);

            let cmd = TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_NONOTIFY | TPM_RETURNCMD,
                pt.x,
                pt.y,
                None,
                hwnd,
                None,
            );
            let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(menu);

            match cmd.0 as usize {
                CMD_SHOW => {
                    let _ = tx.send(TrayEvent::ShowWindow);
                }
                CMD_CHECK_UPDATES => {
                    let _ = tx.send(TrayEvent::CheckUpdates);
                }
                CMD_UPDATE_ALL => {
                    let _ = tx.send(TrayEvent::UpdateAll);
                }
                CMD_QUIT => {
                    let _ = tx.send(TrayEvent::QuitApp);
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{TrayBadgeStatus, composite_tray_icon_rgba};

    #[test]
    fn tray_badge_compositor_draws_distinct_status_pixels() {
        let base = [0u8; 32 * 32 * 4];
        let idle = composite_tray_icon_rgba(&base, TrayBadgeStatus::Idle.badge_rgb());
        let updates =
            composite_tray_icon_rgba(&base, TrayBadgeStatus::UpdatesAvailable(3).badge_rgb());
        let error = composite_tray_icon_rgba(&base, TrayBadgeStatus::Error(1).badge_rgb());

        // Bottom-right badge center pixel (24, 24)
        let p = (24 * 32 + 24) * 4;
        assert_eq!(&idle[p..p + 4], &[0, 0, 0, 0]);
        assert_eq!(&updates[p..p + 4], &[14, 165, 233, 255]);
        assert_eq!(&error[p..p + 4], &[239, 68, 68, 255]);
    }
}
