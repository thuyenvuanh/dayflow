//! OPS-8 SPL-2 (PRP `splash`, ADR D14): the startup splash window on Windows.
//!
//! A borderless Win32 popup painted with GDI from the pre-rendered art in
//! `ui::kit::splash`. It needs no GPU, so it shows while iced is still starting
//! wgpu. It runs its own thread and message loop, because `main` is busy
//! (blocked in renderer setup) until the app window is ready.
//!
//! Spec (design v5 `SplashSpec`): 360 x 220 logical px, centred in the work
//! area of the monitor under the mouse; the art for that monitor's DPI, drawn
//! 1:1 when an exported scale matches; DWM draws the round corners, the shadow
//! and the 1 px `borderColor-default` border. Not in the taskbar or Alt+Tab,
//! never takes focus. Closed by [`Splash`]'s `Drop`; closes itself after
//! [`SAFETY_TIMEOUT_MS`] if the app never does.

use std::sync::mpsc;
use std::thread::JoinHandle;

use crate::ui::kit::splash as kit;

/// Closes the splash even if the app hangs or never draws.
const SAFETY_TIMEOUT_MS: u32 = 15_000;

/// The open splash. Dropping it closes the window and joins its thread.
pub struct Splash {
    /// `HWND` as an integer (a raw pointer is not `Send`).
    hwnd: isize,
    thread: Option<JoinHandle<()>>,
}

impl Splash {
    /// Shows the splash and returns once it is on screen; `None` when it could
    /// not be created (the app then starts without one).
    pub fn show(dark: bool) -> Option<Splash> {
        let (tx, rx) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("splash".into())
            .spawn(move || imp::run(dark, &tx))
            .map_err(|e| tracing::warn!("splash thread: {e}"))
            .ok()?;
        match rx.recv() {
            Ok(Some(hwnd)) => Some(Splash {
                hwnd,
                thread: Some(thread),
            }),
            _ => {
                let _ = thread.join();
                None
            }
        }
    }
}

impl Drop for Splash {
    fn drop(&mut self) {
        let Some(thread) = self.thread.take() else {
            return;
        };
        // A finished thread means the window closed itself (safety timeout);
        // its handle may since belong to another window, so leave it alone.
        if !thread.is_finished() {
            imp::close(self.hwnd);
        }
        let _ = thread.join();
    }
}

/// Decoded art as a top-down 32-bit BGRX DIB.
struct Pixels {
    width: i32,
    height: i32,
    bgrx: Vec<u8>,
}

fn decode(png_bytes: &[u8]) -> Option<Pixels> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png_bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|e| tracing::warn!("splash art: {e}"))
        .ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| tracing::warn!("splash art: {e}"))
        .ok()?;
    let channels = info.color_type.samples();
    if channels < 3 {
        tracing::warn!("splash art: not RGB");
        return None;
    }
    let pixels = (info.width * info.height) as usize;
    let mut bgrx = Vec::with_capacity(pixels * 4);
    for px in buf.chunks_exact(channels).take(pixels) {
        bgrx.extend_from_slice(&[px[2], px[1], px[0], 0]);
    }
    Some(Pixels {
        width: info.width as i32,
        height: info.height as i32,
        bgrx,
    })
}

#[allow(unsafe_code)] // ADR D14: Win32 FFI, one call per `unsafe` block.
mod imp {
    use std::sync::mpsc::Sender;

    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
        DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
    };
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, DIB_RGB_COLORS, EndPaint,
        GetMonitorInfoW, HALFTONE, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
        PAINTSTRUCT, SRCCOPY, SetStretchBltMode, StretchDIBits, UpdateWindow,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Controls::MARGINS;
    use windows_sys::Win32::UI::HiDpi::{
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
        SetThreadDpiAwarenessContext,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
        GWLP_USERDATA, GetCursorPos, GetMessageW, GetWindowLongPtrW, IDC_APPSTARTING, LoadCursorW,
        MA_NOACTIVATE, MSG, PostMessageW, PostQuitMessage, RegisterClassExW, SW_SHOWNOACTIVATE,
        SetTimer, SetWindowLongPtrW, ShowWindow, TranslateMessage, WM_CLOSE, WM_DESTROY,
        WM_ERASEBKGND, WM_MOUSEACTIVATE, WM_NCDESTROY, WM_PAINT, WM_TIMER, WNDCLASSEXW,
        WS_EX_TOOLWINDOW, WS_POPUP,
    };

    use super::{Pixels, SAFETY_TIMEOUT_MS, decode, kit};

    /// UTF-16, NUL-terminated.
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// The splash thread: create, report the window (or `None`), pump messages
    /// until it is destroyed.
    pub(super) fn run(dark: bool, ready: &Sender<Option<isize>>) {
        let hwnd = create(dark);
        let _ = ready.send(hwnd.map(|h| h as isize));
        if hwnd.is_none() {
            return;
        }
        // SAFETY: MSG is plain data; zero is a valid initial value.
        let mut msg: MSG = unsafe { std::mem::zeroed() };
        loop {
            // SAFETY: `msg` is a valid out pointer; null HWND = this thread's windows.
            let got = unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) };
            if got <= 0 {
                break;
            }
            // SAFETY: `msg` was filled by GetMessageW.
            unsafe { TranslateMessage(&msg) };
            // SAFETY: as above.
            unsafe { DispatchMessageW(&msg) };
        }
    }

    /// Asks the splash thread to close its window (the thread then ends).
    pub(super) fn close(hwnd: isize) {
        // SAFETY: posting to a window that is already gone fails harmlessly.
        unsafe { PostMessageW(hwnd as HWND, WM_CLOSE, 0, 0) };
    }

    fn create(dark: bool) -> Option<HWND> {
        // Physical pixels on this thread only; winit sets the process mode later.
        // SAFETY: plain call with a predefined context value.
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };

        let (work, dpi) = monitor_under_cursor()?;
        let scale = dpi as f32 / 96.0;
        let art = kit::art(dark, scale);
        let pixels = Box::new(decode(art.png)?);
        let (x, y, w, h) = crate::startup::splash_rect(work, scale);

        // SAFETY: null = the module of the running exe.
        let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
        let class = wide("DayflowSplash");
        // SAFETY: system cursor, no instance needed.
        let cursor = unsafe { LoadCursorW(std::ptr::null_mut(), IDC_APPSTARTING) };
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: std::ptr::null_mut(),
            hCursor: cursor,
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class.as_ptr(),
            hIconSm: std::ptr::null_mut(),
        };
        // SAFETY: `wc` and the class name outlive the call. Registering twice
        // (a second splash in one process) fails and the old class is reused.
        unsafe { RegisterClassExW(&wc) };
        let title = wide("Dayflow");
        // SAFETY: class registered above; strings live until the call returns.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                class.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                x,
                y,
                w,
                h,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                instance,
                std::ptr::null(),
            )
        };
        if hwnd.is_null() {
            tracing::warn!("splash: CreateWindowExW failed");
            return None;
        }
        // The window owns the pixels from here; freed on WM_NCDESTROY.
        let raw = Box::into_raw(pixels);
        // SAFETY: `hwnd` is ours; the pointer stays valid until WM_NCDESTROY.
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw as isize) };
        dwm_frame(hwnd, dark);
        // SAFETY: valid window, timer id 1 owned by it.
        unsafe { SetTimer(hwnd, 1, SAFETY_TIMEOUT_MS, None) };
        // SAFETY: valid window.
        unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        // SAFETY: valid window; paints now instead of at the next idle.
        unsafe { UpdateWindow(hwnd) };
        Some(hwnd)
    }

    /// Work area `(x, y, w, h)` and effective DPI of the monitor under the mouse.
    fn monitor_under_cursor() -> Option<((i32, i32, i32, i32), u32)> {
        let mut pt = POINT { x: 0, y: 0 };
        // SAFETY: valid out pointer. On failure (0, 0) picks the main monitor.
        unsafe { GetCursorPos(&mut pt) };
        // SAFETY: plain call; NEAREST always returns a monitor.
        let monitor = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
        // SAFETY: MONITORINFO is plain data.
        let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        // SAFETY: `info` is a valid out pointer with `cbSize` set.
        if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
            tracing::warn!("splash: GetMonitorInfoW failed");
            return None;
        }
        let (mut dx, mut dy) = (96, 96);
        // SAFETY: valid out pointers.
        let hr = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) };
        if hr < 0 || dx == 0 {
            dx = 96;
        }
        let RECT {
            left,
            top,
            right,
            bottom,
        } = info.rcWork;
        Some(((left, top, right - left, bottom - top), dx))
    }

    /// Round corners, shadow and the theme's border, drawn by DWM.
    fn dwm_frame(hwnd: HWND, dark: bool) {
        let corner = DWMWCP_ROUND;
        // SAFETY: pointer to a live i32 of the size passed.
        unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                (&raw const corner).cast(),
                std::mem::size_of_val(&corner) as u32,
            )
        };
        let border = kit::colorref(kit::border(dark));
        // SAFETY: pointer to a live u32 of the size passed.
        unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR as u32,
                (&raw const border).cast(),
                std::mem::size_of_val(&border) as u32,
            )
        };
        // A popup gets the DWM shadow once its frame reaches into the client
        // area (what winit does for `undecorated_shadow`).
        let margins = MARGINS {
            cxLeftWidth: 1,
            cxRightWidth: 1,
            cyTopHeight: 1,
            cyBottomHeight: 1,
        };
        // SAFETY: pointer to live margins.
        unsafe { DwmExtendFrameIntoClientArea(hwnd, &margins) };
    }

    fn pixels(hwnd: HWND) -> Option<&'static Pixels> {
        // SAFETY: valid window; the value is ours (set in `create`) or 0.
        let raw = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const Pixels;
        // SAFETY: non-null values point at the boxed pixels until WM_NCDESTROY,
        // and messages for one window run on this thread only.
        unsafe { raw.as_ref() }
    }

    fn paint(hwnd: HWND) {
        // SAFETY: PAINTSTRUCT is plain data.
        let mut ps: PAINTSTRUCT = unsafe { std::mem::zeroed() };
        // SAFETY: valid window, valid out pointer; paired with EndPaint below.
        let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
        if let Some(px) = pixels(hwnd) {
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            // SAFETY: valid window and out pointer.
            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut rect) };
            let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
            if (w, h) != (px.width, px.height) {
                // SAFETY: valid DC from BeginPaint.
                unsafe { SetStretchBltMode(hdc, HALFTONE) };
            }
            // SAFETY: BITMAPINFO is plain data.
            let mut bmi: BITMAPINFO = unsafe { std::mem::zeroed() };
            bmi.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: px.width,
                // Negative = rows top-down, as decoded.
                biHeight: -px.height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..bmi.bmiHeader
            };
            // SAFETY: `bgrx` holds width * height 32-bit pixels described by `bmi`.
            unsafe {
                StretchDIBits(
                    hdc,
                    0,
                    0,
                    w,
                    h,
                    0,
                    0,
                    px.width,
                    px.height,
                    px.bgrx.as_ptr().cast(),
                    &bmi,
                    DIB_RGB_COLORS,
                    SRCCOPY,
                )
            };
        }
        // SAFETY: pairs the BeginPaint above.
        unsafe { EndPaint(hwnd, &ps) };
    }

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_PAINT => {
                paint(hwnd);
                0
            }
            // The art covers every pixel; skipping the erase avoids a flash.
            WM_ERASEBKGND => 1,
            WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
            WM_TIMER | WM_CLOSE => {
                // SAFETY: our window, on its own thread.
                unsafe { DestroyWindow(hwnd) };
                0
            }
            WM_DESTROY => {
                // SAFETY: ends this thread's message loop.
                unsafe { PostQuitMessage(0) };
                0
            }
            WM_NCDESTROY => {
                // SAFETY: valid window until this message returns.
                let raw = unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) } as *mut Pixels;
                if !raw.is_null() {
                    // SAFETY: the pointer came from Box::into_raw in `create`
                    // and was just cleared, so it is freed once.
                    drop(unsafe { Box::from_raw(raw) });
                }
                // SAFETY: default handling with the original arguments.
                unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
            }
            // SAFETY: default handling with the original arguments.
            _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
        }
    }
}
