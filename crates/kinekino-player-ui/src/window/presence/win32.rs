//! Windows window icon (`WM_SETICON`) and tray presence (`Shell_NotifyIconW`) adapter
//! using the existing mascot-derived PNG icon set (`presence::icon`, ADR 20261031111316,
//! ADR 20261107231529).
use super::icon::png_bytes;
use super::tray::{Activation, TOOLTIP, TrayError, TrayPresence};
use std::sync::mpsc;
use std::thread::JoinHandle;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Shell::{
                NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
                Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                CreateIconFromResourceEx, CreateWindowExW, DefWindowProcW, DestroyIcon,
                DestroyWindow, DispatchMessageW, GetMessageW, HICON, HWND_MESSAGE, ICON_BIG,
                ICON_SMALL, LR_DEFAULTCOLOR, MSG, PostMessageW, PostQuitMessage, RegisterClassW,
                SW_RESTORE, SendMessageW, SetForegroundWindow, ShowWindow, TranslateMessage,
                WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_CLOSE, WM_DESTROY, WM_LBUTTONDBLCLK,
                WM_LBUTTONUP, WM_SETICON, WNDCLASSW,
            },
        },
    },
    core::w,
};

const TRAY_CALLBACK_MSG: u32 = WM_APP + 1;
const TRAY_ICON_ID: u32 = 1;

/// Owned `HICON` handles attached to one Win32 player window (`ICON_SMALL` + `ICON_BIG`).
pub struct WindowIcons {
    hwnd: usize,
    small: HICON,
    big: HICON,
}

impl WindowIcons {
    /// Decodes the embedded 16px and 32px mascot PNGs into `HICON`s and applies them via
    /// `WM_SETICON`.
    pub fn apply(hwnd: HWND) -> Result<Self, String> {
        let small_bytes = png_bytes(16).ok_or_else(|| "missing 16px app icon".to_string())?;
        let big_bytes = png_bytes(32).ok_or_else(|| "missing 32px app icon".to_string())?;
        let small = hicon_from_png(16, small_bytes)?;
        let big = match hicon_from_png(32, big_bytes) {
            Ok(h) => h,
            Err(e) => {
                // SAFETY: `small` was created by `CreateIconFromResourceEx`.
                unsafe {
                    let _ = DestroyIcon(small);
                }
                return Err(e);
            }
        };
        // SAFETY: `hwnd` is the live player window; both icons stay alive until `Self` drops.
        unsafe {
            let _ = SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_SMALL as usize)),
                Some(LPARAM(small.0 as isize)),
            );
            let _ = SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_BIG as usize)),
                Some(LPARAM(big.0 as isize)),
            );
        }
        Ok(Self {
            hwnd: hwnd.0 as usize,
            small,
            big,
        })
    }

    pub fn matches(&self, hwnd: HWND) -> bool {
        self.hwnd == hwnd.0 as usize
    }
}

impl Drop for WindowIcons {
    fn drop(&mut self) {
        // SAFETY: `small` and `big` were created by `CreateIconFromResourceEx`.
        unsafe {
            let _ = DestroyIcon(self.small);
            let _ = DestroyIcon(self.big);
        }
    }
}

/// Decodes a PNG-encoded icon asset into a Win32 `HICON` (Windows Vista+ PNG icon support).
pub fn hicon_from_png(size: u32, bytes: &[u8]) -> Result<HICON, String> {
    // SAFETY: `bytes` is a valid PNG slice; `CreateIconFromResourceEx` reads only within it.
    unsafe {
        CreateIconFromResourceEx(
            bytes,
            true,
            0x0003_0000,
            size as i32,
            size as i32,
            LR_DEFAULTCOLOR,
        )
    }
    .map_err(|e| format!("CreateIconFromResourceEx({size}px): {e}"))
}

/// Restores and brings `hwnd` to the foreground when the tray icon is activated.
pub fn activate_window(hwnd: HWND) -> Result<(), String> {
    // SAFETY: `hwnd` is the live player window handle.
    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
        let _ = SetForegroundWindow(hwnd);
    }
    Ok(())
}

struct Win32Tray {
    activation: Activation,
    hwnd: usize,
    thread: Option<JoinHandle<()>>,
}

impl TrayPresence for Win32Tray {
    fn take_activation(&self) -> bool {
        self.activation.take()
    }
}

impl Drop for Win32Tray {
    fn drop(&mut self) {
        if self.hwnd != 0 {
            let hwnd = HWND(self.hwnd as *mut _);
            // SAFETY: posts `WM_CLOSE` to our own message-only tray window to trigger `NIM_DELETE`.
            unsafe {
                let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

struct TrayThreadState {
    activation: Activation,
    nid: NOTIFYICONDATAW,
    icon: HICON,
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        TRAY_CALLBACK_MSG => {
            let event = (lparam.0 as u32) & 0xffff;
            if event == WM_LBUTTONUP || event == WM_LBUTTONDBLCLK {
                let ptr = unsafe {
                    windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(
                        hwnd,
                        windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                    )
                } as *const TrayThreadState;
                if !ptr.is_null() {
                    // SAFETY: `ptr` points to the live `TrayThreadState` owned by this thread until `WM_DESTROY`.
                    unsafe { (*ptr).activation.raise() };
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let ptr = unsafe {
                windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                    hwnd,
                    windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                    0,
                )
            } as *mut TrayThreadState;
            if !ptr.is_null() {
                // SAFETY: takes ownership back and removes the tray icon + destroys HICON.
                let state = unsafe { Box::from_raw(ptr) };
                unsafe {
                    let _ = Shell_NotifyIconW(NIM_DELETE, &state.nid);
                    let _ = DestroyIcon(state.icon);
                }
            }
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// Registers a Windows notification-area tray icon on a dedicated message-loop thread.
pub fn install_tray() -> Result<Box<dyn TrayPresence>, TrayError> {
    let icon_bytes =
        png_bytes(32).ok_or_else(|| TrayError::Failed("missing 32px app icon".into()))?;
    let activation = Activation::default();
    let thread_activation = activation.clone();
    let (ready_tx, ready_rx) = mpsc::channel::<Result<usize, TrayError>>();

    let thread = std::thread::Builder::new()
        .name("tray".into())
        .spawn(move || {
            let icon = match hicon_from_png(32, icon_bytes) {
                Ok(h) => h,
                Err(e) => {
                    let _ = ready_tx.send(Err(TrayError::Failed(e)));
                    return;
                }
            };
            // SAFETY: registers a private window class and creates a message-only window on this thread.
            let hwnd = unsafe {
                let instance = GetModuleHandleW(None).unwrap_or_default();
                let class_name = w!("KinekinoTrayMessageWindow");
                let wc = WNDCLASSW {
                    lpfnWndProc: Some(tray_wnd_proc),
                    hInstance: instance.into(),
                    lpszClassName: class_name,
                    ..Default::default()
                };
                let _ = RegisterClassW(&wc);
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    class_name,
                    w!("kinekino"),
                    WINDOW_STYLE::default(),
                    0,
                    0,
                    0,
                    0,
                    Some(HWND_MESSAGE),
                    None,
                    Some(instance.into()),
                    None,
                )
            };
            let hwnd = match hwnd {
                Ok(h) => h,
                Err(e) => {
                    unsafe {
                        let _ = DestroyIcon(icon);
                    }
                    let _ = ready_tx.send(Err(TrayError::Failed(format!(
                        "CreateWindowExW(tray): {e}"
                    ))));
                    return;
                }
            };

            let mut tip = [0u16; 128];
            for (dst, ch) in tip.iter_mut().zip(TOOLTIP.encode_utf16()) {
                *dst = ch;
            }
            let nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: TRAY_ICON_ID,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: TRAY_CALLBACK_MSG,
                hIcon: icon,
                szTip: tip,
                ..Default::default()
            };

            // SAFETY: `nid` references the live `hwnd` and `icon` created on this thread.
            let added = unsafe { Shell_NotifyIconW(NIM_ADD, &nid) }.as_bool();
            if !added {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                    let _ = DestroyIcon(icon);
                }
                let _ = ready_tx.send(Err(TrayError::Unsupported));
                return;
            }

            let state = Box::new(TrayThreadState {
                activation: thread_activation,
                nid,
                icon,
            });
            let state_ptr = Box::into_raw(state);
            unsafe {
                windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                    hwnd,
                    windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                    state_ptr as isize,
                );
            }

            let _ = ready_tx.send(Ok(hwnd.0 as usize));

            let mut msg = MSG::default();
            // SAFETY: standard Win32 message loop for the message-only tray window.
            unsafe {
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        })
        .map_err(|e| TrayError::Failed(e.to_string()))?;

    let hwnd = ready_rx
        .recv()
        .map_err(|_| TrayError::Failed("tray thread exited before registering".into()))??;

    Ok(Box::new(Win32Tray {
        activation,
        hwnd,
        thread: Some(thread),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::WM_GETICON;

    #[test]
    fn hicon_from_embedded_mascot_pngs_succeeds() {
        for size in [16u32, 24, 32, 48, 64] {
            let bytes = png_bytes(size).expect("embedded icon present");
            let hicon = hicon_from_png(size, bytes).expect("CreateIconFromResourceEx succeeds");
            assert!(!hicon.0.is_null(), "{size}px HICON must be non-null");
            unsafe {
                DestroyIcon(hicon).expect("DestroyIcon succeeds");
            }
        }
    }

    #[test]
    fn window_icon_applies_small_and_big_icons_to_win32_window() {
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("kinekino-icon-test"),
                WINDOW_STYLE::default(),
                0,
                0,
                16,
                16,
                None,
                None,
                None,
                None,
            )
            .expect("create test window")
        };
        let icons = WindowIcons::apply(hwnd).expect("apply window icons");
        assert!(icons.matches(hwnd));
        let got_small =
            unsafe { SendMessageW(hwnd, WM_GETICON, Some(WPARAM(ICON_SMALL as usize)), None) };
        let got_big =
            unsafe { SendMessageW(hwnd, WM_GETICON, Some(WPARAM(ICON_BIG as usize)), None) };
        assert_ne!(got_small.0, 0, "ICON_SMALL must be set");
        assert_ne!(got_big.0, 0, "ICON_BIG must be set");
        drop(icons);
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }

    #[test]
    fn win32_tray_registers_and_removes_cleanly() {
        match install_tray() {
            Ok(tray) => {
                assert!(!tray.take_activation());
                drop(tray);
            }
            Err(TrayError::Unsupported) => {
                // Headless sessions without explorer.exe shell may refuse NIM_ADD.
            }
            Err(TrayError::Failed(e)) => panic!("unexpected tray error: {e}"),
        }
    }
}
