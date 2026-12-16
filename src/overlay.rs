use std::mem;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, GetMonitorInfoW,
    ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HMONITOR,
    MONITORINFO,
};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, LoadCursorW, PeekMessageW,
    PostThreadMessageW, RegisterClassW, SetWindowPos, TranslateMessage,
    UpdateLayeredWindow, CS_HREDRAW, CS_VREDRAW, HWND_TOPMOST, IDC_ARROW, MSG, PM_REMOVE,
    SWP_NOACTIVATE, SWP_SHOWWINDOW, ULW_ALPHA, WM_DESTROY, WM_QUIT, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::config::{self, Config};
use crate::ctl::{self, Command};
use crate::font::{self, LoadedFont};
use crate::render;

const CLASS_NAME: &str = "FullscreenWatermarkOverlay";
static RUNNING: AtomicBool = AtomicBool::new(false);

struct MonitorGeom {
    x: i32,
    y: i32,
    w: u32,
    h: u32,
}

struct OverlayState {
    cfg: Config,
    font: LoadedFont,
    visible: bool,
}

pub fn run_daemon() -> Result<(), String> {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Err("水印已在运行".into());
    }

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let cfg = config::load_active()?;
    let font = font::load_font(&cfg.font.default)?;
    println!(
        "[watermark] run profile={} font={} enabled={}",
        cfg.profile_name, font.family, cfg.enabled
    );

    let state = Arc::new(Mutex::new(OverlayState {
        visible: cfg.enabled,
        cfg,
        font,
    }));

    let (tx, rx) = std::sync::mpsc::channel::<Command>();
    let pipe_tx = tx.clone();
    thread::spawn(move || {
        if let Err(e) = ctl::serve_pipe(pipe_tx) {
            eprintln!("[watermark] pipe: {e}");
        }
    });

    let ui_thread_id = unsafe { windows::Win32::System::Threading::GetCurrentThreadId() };

    thread::spawn({
        let state = state.clone();
        move || {
            while let Ok(cmd) = rx.recv() {
                let quit = matches!(cmd, Command::Quit);
                apply_command(&state, cmd);
                unsafe {
                    if quit {
                        RUNNING.store(false, Ordering::SeqCst);
                        let _ = PostThreadMessageW(ui_thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
                    } else {
                        let _ =
                            PostThreadMessageW(ui_thread_id, WM_APP_REFRESH, WPARAM(0), LPARAM(0));
                    }
                }
            }
        }
    });

    let result = unsafe { run_message_loop(state) };
    ctl::clear_pid();
    result
}

const WM_APP_REFRESH: u32 = 0x8001;

fn apply_command(state: &Arc<Mutex<OverlayState>>, cmd: Command) {
    let mut st = state.lock().unwrap();
    match cmd {
        Command::On => st.visible = true,
        Command::Off => st.visible = false,
        Command::Toggle => st.visible = !st.visible,
        Command::Reload => match config::load_active() {
            Ok(cfg) => {
                match font::load_font(&cfg.font.default) {
                    Ok(f) => st.font = f,
                    Err(e) => eprintln!("[watermark] font: {e}"),
                }
                st.visible = cfg.enabled;
                st.cfg = cfg;
                println!("[watermark] reloaded");
            }
            Err(e) => eprintln!("[watermark] reload: {e}"),
        },
        Command::Quit => {
            RUNNING.store(false, Ordering::SeqCst);
        }
        Command::Status => {}
    }
}

unsafe fn run_message_loop(state: Arc<Mutex<OverlayState>>) -> Result<(), String> {
    use windows::core::w;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;

    let hinst = GetModuleHandleW(None).map_err(|e| e.to_string())?;
    let class_w: Vec<u16> = CLASS_NAME.encode_utf16().chain(std::iter::once(0)).collect();

    let wc = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(wnd_proc),
        hInstance: hinst.into(),
        lpszClassName: PCWSTR(class_w.as_ptr()),
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
        ..Default::default()
    };
    if RegisterClassW(&wc) == 0 {
        // may already be registered
    }

    let monitors = enum_monitors();
    if monitors.is_empty() {
        return Err("未找到显示器".into());
    }

    let mut hwnds: Vec<HWND> = Vec::new();
    for m in &monitors {
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            PCWSTR(class_w.as_ptr()),
            w!("Fullscreen Watermark"),
            WS_POPUP,
            m.x,
            m.y,
            m.w as i32,
            m.h as i32,
            None,
            None,
            Some(hinst.into()),
            None,
        )
        .map_err(|e| format!("CreateWindowEx: {e}"))?;

        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            m.x,
            m.y,
            m.w as i32,
            m.h as i32,
            SWP_SHOWWINDOW | SWP_NOACTIVATE,
        );
        hwnds.push(hwnd);
    }

    paint_all(&hwnds, &monitors, &state);

    let tick = {
        let st = state.lock().unwrap();
        config::tick_interval_secs(&st.cfg)
    };
    let mut next = Instant::now() + Duration::from_secs(tick);

    let mut msg = MSG::default();
    loop {
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            if msg.message == WM_QUIT {
                for h in &hwnds {
                    let _ = DestroyWindow(*h);
                }
                RUNNING.store(false, Ordering::SeqCst);
                return Ok(());
            }
            if msg.message == WM_APP_REFRESH {
                let monitors = enum_monitors();
                paint_all(&hwnds, &monitors, &state);
                let tick = {
                    let st = state.lock().unwrap();
                    config::tick_interval_secs(&st.cfg)
                };
                next = Instant::now() + Duration::from_secs(tick);
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        if !RUNNING.load(Ordering::SeqCst) {
            break;
        }

        if Instant::now() >= next {
            // reload time content
            if let Ok(mut st) = state.lock() {
                if let Ok(cfg) = config::load_active() {
                    st.cfg = cfg;
                }
            }
            let monitors = enum_monitors();
            paint_all(&hwnds, &monitors, &state);
            let tick = {
                let st = state.lock().unwrap();
                config::tick_interval_secs(&st.cfg)
            };
            next = Instant::now() + Duration::from_secs(tick);
        }

        thread::sleep(Duration::from_millis(50));
    }

    for h in &hwnds {
        let _ = DestroyWindow(*h);
    }
    RUNNING.store(false, Ordering::SeqCst);
    Ok(())
}

unsafe fn paint_all(hwnds: &[HWND], monitors: &[MonitorGeom], state: &Arc<Mutex<OverlayState>>) {
    let st = state.lock().unwrap();
    for (i, hwnd) in hwnds.iter().enumerate() {
        let m = match monitors.get(i) {
            Some(m) => m,
            None => continue,
        };
        if !st.visible || !st.cfg.enabled {
            let empty = render::RgbaImage {
                width: m.w,
                height: m.h,
                pixels: vec![0u8; (m.w as usize) * (m.h as usize) * 4],
            };
            let _ = update_layered(*hwnd, m, &empty);
            continue;
        }
        // monitors filter
        if st.cfg.monitors != "all" {
            let ok = st
                .cfg
                .monitors
                .split(',')
                .filter_map(|s| s.trim().parse::<usize>().ok())
                .any(|n| n == i);
            if !ok {
                let empty = render::RgbaImage {
                    width: m.w,
                    height: m.h,
                    pixels: vec![0u8; (m.w as usize) * (m.h as usize) * 4],
                };
                let _ = update_layered(*hwnd, m, &empty);
                continue;
            }
        }
        let img = render::render_screen(&st.cfg, &st.font, m.w, m.h);
        if let Err(e) = update_layered(*hwnd, m, &img) {
            eprintln!("[watermark] update: {e}");
        }
    }
}

unsafe fn update_layered(hwnd: HWND, m: &MonitorGeom, img: &render::RgbaImage) -> Result<(), String> {
    use windows::Win32::Graphics::Gdi::{BLENDFUNCTION, HGDIOBJ};

    let hdc_screen = GetDC(None);
    if hdc_screen.is_invalid() {
        return Err("GetDC failed".into());
    }
    let hdc_mem = CreateCompatibleDC(Some(hdc_screen));
    if hdc_mem.is_invalid() {
        ReleaseDC(None, hdc_screen);
        return Err("CreateCompatibleDC failed".into());
    }

    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: img.width as i32,
            biHeight: -(img.height as i32), // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0 as u32,
            ..Default::default()
        },
        ..Default::default()
    };

    let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
    let hbmp = CreateDIBSection(
        Some(hdc_mem),
        &bmi,
        DIB_RGB_COLORS,
        &mut bits,
        None,
        0,
    )
    .map_err(|e| e.to_string())?;

    if !bits.is_null() {
        std::ptr::copy_nonoverlapping(
            img.pixels.as_ptr(),
            bits as *mut u8,
            img.pixels.len(),
        );
    }

    let old = SelectObject(hdc_mem, HGDIOBJ(hbmp.0));
    let blend = BLENDFUNCTION {
        BlendOp: 0, // AC_SRC_OVER
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: 1, // AC_SRC_ALPHA
    };
    let ppt_src = POINT { x: 0, y: 0 };
    let ppt_dst = POINT { x: m.x, y: m.y };
    let psize = SIZE {
        cx: img.width as i32,
        cy: img.height as i32,
    };

    let ok = UpdateLayeredWindow(
        hwnd,
        Some(hdc_screen),
        Some(&ppt_dst),
        Some(&psize),
        Some(hdc_mem),
        Some(&ppt_src),
        windows::Win32::Foundation::COLORREF(0),
        Some(&blend),
        ULW_ALPHA,
    );

    SelectObject(hdc_mem, old);
    let _ = DeleteObject(HGDIOBJ(hbmp.0));
    let _ = DeleteDC(hdc_mem);
    ReleaseDC(None, hdc_screen);

    if ok.is_err() {
        return Err("UpdateLayeredWindow failed".into());
    }
    Ok(())
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_DESTROY {
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, w, l)
}

fn enum_monitors() -> Vec<MonitorGeom> {
    let mut out: Vec<MonitorGeom> = Vec::new();
    unsafe {
        let _ = windows::Win32::Graphics::Gdi::EnumDisplayMonitors(
            None,
            None,
            Some(monitor_enum_proc),
            LPARAM(&mut out as *mut _ as isize),
        );
    }
    out
}

unsafe extern "system" fn monitor_enum_proc(
    hmonitor: HMONITOR,
    _hdc: windows::Win32::Graphics::Gdi::HDC,
    _lprc: *mut RECT,
    lparam: LPARAM,
) -> windows::core::BOOL {
    let out = &mut *(lparam.0 as *mut Vec<MonitorGeom>);
    let mut mi = MONITORINFO {
        cbSize: mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetMonitorInfoW(hmonitor, &mut mi).as_bool() {
        let r = mi.rcMonitor;
        out.push(MonitorGeom {
            x: r.left,
            y: r.top,
            w: (r.right - r.left) as u32,
            h: (r.bottom - r.top) as u32,
        });
    }
    windows::core::BOOL(1)
}
