#[cfg(target_os = "windows")]
mod imp {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::sync::Once;

    use tauri::{Emitter, WebviewWindow};
    use windows_sys::core::PCWSTR;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::ValidateRect;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        TrackMouseEvent, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, GetWindowLongPtrW, LoadCursorW, RegisterClassW,
        SetWindowLongPtrW, SetWindowPos, CREATESTRUCTW, GWLP_USERDATA, HTMAXBUTTON, HWND_TOP,
        IDC_ARROW, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_SHOWWINDOW, WM_ERASEBKGND, WM_LBUTTONUP,
        WM_NCCREATE, WM_NCDESTROY, WM_NCHITTEST, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_NCMOUSELEAVE,
        WM_NCMOUSEMOVE, WM_PAINT, WNDCLASSW, WS_CHILD, WS_CLIPSIBLINGS, WS_EX_NOREDIRECTIONBITMAP,
    };

    const CLASS_NAME: &[u16] = &[
        b'N' as u16, b'e' as u16, b'o' as u16, b'T' as u16, b'i' as u16, b'e' as u16,
        b'B' as u16, b'a' as u16, b'S' as u16, b'n' as u16, b'a' as u16, b'p' as u16,
        b'O' as u16, b'v' as u16, b'e' as u16, b'r' as u16, b'l' as u16, b'a' as u16,
        b'y' as u16, 0,
    ];

    static REGISTER_CLASS: Once = Once::new();

    thread_local! {
        static OVERLAYS: RefCell<HashMap<isize, isize>> = RefCell::new(HashMap::new());
    }

    struct OverlayState {
        window: WebviewWindow,
        tracking: bool,
        hovered: bool,
        pressed: bool,
    }

    impl OverlayState {
        fn emit_state(&self, state: &str) {
            let _ = self.window.emit("snap-overlay-state", state);
        }

        fn toggle_maximize(&self) {
            match self.window.is_maximized() {
                Ok(true) => {
                    let _ = self.window.unmaximize();
                }
                Ok(false) => {
                    let _ = self.window.maximize();
                }
                Err(_) => {}
            }
        }
    }

    unsafe fn state_ptr(hwnd: HWND) -> *mut OverlayState {
        GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut OverlayState
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_NCCREATE => {
                let cs = lparam as *const CREATESTRUCTW;
                if !cs.is_null() {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, (*cs).lpCreateParams as isize);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_NCHITTEST => HTMAXBUTTON as LRESULT,
            WM_NCMOUSEMOVE => {
                let ptr = state_ptr(hwnd);
                if !ptr.is_null() {
                    let state = &mut *ptr;
                    if !state.tracking {
                        let mut tme = TRACKMOUSEEVENT {
                            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE | TME_NONCLIENT,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        };
                        if TrackMouseEvent(&mut tme) != 0 {
                            state.tracking = true;
                        }
                    }
                    if !state.hovered {
                        state.hovered = true;
                        if !state.pressed {
                            state.emit_state("hover");
                        }
                    }
                }
                0
            }
            WM_NCMOUSELEAVE => {
                let ptr = state_ptr(hwnd);
                if !ptr.is_null() {
                    let state = &mut *ptr;
                    state.tracking = false;
                    state.hovered = false;
                    state.pressed = false;
                    state.emit_state("normal");
                }
                0
            }
            WM_NCLBUTTONDOWN => {
                let ptr = state_ptr(hwnd);
                if !ptr.is_null() {
                    let state = &mut *ptr;
                    state.pressed = true;
                    state.emit_state("active");
                }
                // Swallow so Windows doesn't enter the classic non-client caption loop.
                0
            }
            WM_NCLBUTTONUP | WM_LBUTTONUP => {
                let ptr = state_ptr(hwnd);
                if !ptr.is_null() {
                    let state = &mut *ptr;
                    let was_pressed = state.pressed;
                    state.pressed = false;
                    state.emit_state(if state.hovered { "hover" } else { "normal" });
                    if was_pressed {
                        state.toggle_maximize();
                    }
                }
                0
            }
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                ValidateRect(hwnd, std::ptr::null());
                0
            }
            WM_NCDESTROY => {
                let ptr = state_ptr(hwnd);
                if !ptr.is_null() {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    drop(Box::from_raw(ptr));
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    unsafe fn ensure_class_registered() {
        REGISTER_CLASS.call_once(|| {
            let hinstance = GetModuleHandleW(std::ptr::null());
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: std::ptr::null_mut(),
                hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: CLASS_NAME.as_ptr() as PCWSTR,
            };
            RegisterClassW(&wc);
        });
    }

    unsafe fn get_or_create_overlay(parent: HWND, window: WebviewWindow) -> Option<HWND> {
        let key = parent as isize;
        if let Some(existing) = OVERLAYS.with(|map| map.borrow().get(&key).copied()) {
            return Some(existing as HWND);
        }

        ensure_class_registered();

        let state = Box::into_raw(Box::new(OverlayState {
            window,
            tracking: false,
            hovered: false,
            pressed: false,
        }));

        let hinstance = GetModuleHandleW(std::ptr::null());
        let hwnd = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP,
            CLASS_NAME.as_ptr() as PCWSTR,
            CLASS_NAME.as_ptr() as PCWSTR,
            WS_CHILD | WS_CLIPSIBLINGS,
            0,
            0,
            0,
            0,
            parent,
            std::ptr::null_mut(),
            hinstance,
            state as *const c_void,
        );

        if hwnd.is_null() {
            return None;
        }

        OVERLAYS.with(|map| {
            map.borrow_mut().insert(key, hwnd as isize);
        });

        Some(hwnd)
    }

    pub fn sync_overlay(
        window: WebviewWindow,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        visible: bool,
    ) -> Result<(), String> {
        let win_for_main = window.clone();
        window
            .run_on_main_thread(move || {
                let Ok(raw_hwnd) = win_for_main.hwnd() else {
                    return;
                };
                let parent = raw_hwnd.0 as HWND;
                let scale = win_for_main.scale_factor().unwrap_or(1.0);

                let px = (x * scale).round() as i32;
                let py = (y * scale).round() as i32;
                let pw = (width * scale).round() as i32;
                let ph = (height * scale).round() as i32;

                unsafe {
                    let Some(overlay) = get_or_create_overlay(parent, win_for_main.clone()) else {
                        return;
                    };

                    if visible && pw > 0 && ph > 0 {
                        SetWindowPos(
                            overlay,
                            HWND_TOP,
                            px,
                            py,
                            pw,
                            ph,
                            SWP_NOACTIVATE | SWP_SHOWWINDOW,
                        );
                    } else {
                        SetWindowPos(
                            overlay,
                            HWND_TOP,
                            0,
                            0,
                            0,
                            0,
                            SWP_NOACTIVATE | SWP_HIDEWINDOW,
                        );
                    }
                }
            })
            .map_err(|e| e.to_string())
    }
}

#[tauri::command]
pub fn sync_maximize_overlay(
    window: tauri::WebviewWindow,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    visible: bool,
) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        imp::sync_overlay(window, x, y, width, height, visible)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window, x, y, width, height, visible);
        Ok(())
    }
}
