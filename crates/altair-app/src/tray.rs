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
    CheckUpdates,
    QuitApp,
}

#[derive(Debug, Clone)]
enum TrayOutMsg {
    Balloon { title: String, message: String },
    Tooltip(String),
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

    /// Updates the tray hover tooltip text.
    pub fn set_tooltip(&self, tooltip: &str) {
        if let Ok(mut q) = self.out_queue.lock() {
            q.push_back(TrayOutMsg::Tooltip(tooltip.to_string()));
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
    use windows::Win32::UI::WindowsAndMessaging::{
        IsIconic, SW_RESTORE, SW_SHOW, SW_SHOWMAXIMIZED, SetForegroundWindow, ShowWindow,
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
            let _ = SetForegroundWindow(hwnd);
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
    use super::{TrayEvent, TrayOutMsg};
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::{Arc, Mutex};
    use tokio::sync::mpsc::UnboundedSender;
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Shell::{
        NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE, NIM_MODIFY,
        NIN_BALLOONUSERCLICK, NIN_SELECT, NOTIFYICONDATAW, Shell_NotifyIconW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, ChangeWindowMessageFilterEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
        DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, HICON,
        IDI_APPLICATION, IMAGE_ICON, LR_DEFAULTCOLOR, LR_SHARED, LoadIconW, LoadImageW,
        MF_SEPARATOR, MF_STRING, MSG, MSGFLT_ALLOW, PostMessageW, PostQuitMessage,
        RegisterClassExW, RegisterWindowMessageW, SetForegroundWindow, TPM_NONOTIFY, TPM_RETURNCMD,
        TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, WM_APP, WM_CLOSE, WM_CONTEXTMENU,
        WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WNDCLASSEXW, WS_EX_TOOLWINDOW,
        WS_OVERLAPPED,
    };
    use windows::core::PCWSTR;

    const WM_TRAY_CALLBACK: u32 = WM_APP + 100;
    const WM_TRAY_FLUSH: u32 = WM_APP + 201;

    const CMD_SHOW: usize = 1001;
    const CMD_CHECK_UPDATES: usize = 1002;
    const CMD_QUIT: usize = 1003;

    struct TrayWinState {
        hwnd: HWND,
        nid: NOTIFYICONDATAW,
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

            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: 1,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: WM_TRAY_CALLBACK,
                hIcon: load_app_tray_icon(hinst),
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
            ShowMenu(HWND, UnboundedSender<TrayEvent>),
            Flush(NOTIFYICONDATAW, Arc<Mutex<VecDeque<TrayOutMsg>>>),
            ReAdd(NOTIFYICONDATAW),
            Close(NOTIFYICONDATAW),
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
                let _ = state.tx.send(TrayEvent::ShowWindow);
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
                        WM_RBUTTONUP | WM_CONTEXTMENU => {
                            Action::ShowMenu(state.hwnd, state.tx.clone())
                        }
                        _ => Action::Handled,
                    }
                }
                WM_TRAY_FLUSH => Action::Flush(state.nid, state.out_queue.clone()),
                WM_CLOSE => Action::Close(state.nid),
                _ => Action::Unhandled,
            }
        });

        match action {
            Action::Handled => LRESULT(0),
            Action::Unhandled => {
                // SAFETY: Default Win32 message dispatch for unhandled window messages.
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
            Action::ShowMenu(menu_hwnd, tx) => {
                show_tray_menu(menu_hwnd, &tx);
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
            Action::Flush(mut nid, out_queue) => {
                flush_outgoing(&mut nid, &out_queue);
                TRAY_STATE.with(|slot| {
                    if let Ok(mut guard) = slot.try_borrow_mut()
                        && let Some(state) = guard.as_mut()
                    {
                        state.nid = nid;
                    }
                });
                LRESULT(0)
            }
            Action::Close(nid) => {
                // SAFETY: Cleanly removes icon and closes the tray message loop outside RefCell borrow.
                unsafe {
                    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
                    let _ = DestroyWindow(hwnd);
                    PostQuitMessage(0);
                }
                LRESULT(0)
            }
        }
    }

    fn flush_outgoing(nid: &mut NOTIFYICONDATAW, out_queue: &Arc<Mutex<VecDeque<TrayOutMsg>>>) {
        let pending: Vec<TrayOutMsg> = {
            let Ok(mut q) = out_queue.lock() else {
                return;
            };
            q.drain(..).collect()
        };

        for item in pending {
            match item {
                TrayOutMsg::Tooltip(tip) => {
                    nid.uFlags = NIF_TIP;
                    copy_utf16_into(&mut nid.szTip, &tip);
                    // SAFETY: Updates tooltip on valid thread-owned NOTIFYICONDATAW.
                    unsafe {
                        let _ = Shell_NotifyIconW(NIM_MODIFY, nid);
                    }
                }
                TrayOutMsg::Balloon { title, message } => {
                    nid.uFlags = NIF_INFO;
                    nid.dwInfoFlags = NIIF_INFO;
                    copy_utf16_into(&mut nid.szInfoTitle, &title);
                    copy_utf16_into(&mut nid.szInfo, &message);
                    // SAFETY: Displays native Windows notification from the tray icon.
                    unsafe {
                        let _ = Shell_NotifyIconW(NIM_MODIFY, nid);
                    }
                }
            }
        }
    }

    fn show_tray_menu(hwnd: HWND, tx: &UnboundedSender<TrayEvent>) {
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
            let lbl_quit = utf16_null(if cfg!(debug_assertions) {
                "Quit Altair [DEV]"
            } else {
                "Quit Altair"
            });

            let _ = AppendMenuW(menu, MF_STRING, CMD_SHOW, PCWSTR(lbl_show.as_ptr()));
            let _ = AppendMenuW(menu, MF_STRING, CMD_CHECK_UPDATES, PCWSTR(lbl_upd.as_ptr()));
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
                CMD_QUIT => {
                    let _ = tx.send(TrayEvent::QuitApp);
                }
                _ => {}
            }
        }
    }
}
