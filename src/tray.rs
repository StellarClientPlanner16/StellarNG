use eframe::egui;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    Show,
    QuickConnect,
    Quit,
}

pub struct TrayHandle {
    _tray_icon: Option<TrayIcon>,
    pub rx: mpsc::Receiver<TrayCommand>,
}

pub fn init_tray(
    ctx: &egui::Context,
    hwnd_raw: isize,
    minimized_flag: Arc<AtomicBool>,
) -> TrayHandle {
    let (tx, rx) = mpsc::channel::<TrayCommand>();

    let menu = Menu::new();
    let show_item = MenuItem::new("باز کردن StellarNG", true, None);
    let connect_item = MenuItem::new("اتصال سریع", true, None);
    let quit_item = MenuItem::new("خروج", true, None);

    let show_id = show_item.id().clone();
    let connect_id = connect_item.id().clone();
    let quit_id = quit_item.id().clone();

    let _ = menu.append(&show_item);
    let _ = menu.append(&connect_item);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&quit_item);

    let icon = build_stellar_icon();
    let tray_icon = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("StellarNG")
        .with_icon(icon)
        .build()
        .ok();

    let ctx_icon = ctx.clone();
    let tx_icon = tx.clone();
    let min_icon = Arc::clone(&minimized_flag);
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            min_icon.store(false, Ordering::SeqCst);
            restore_window_win32(hwnd_raw);
            let _ = tx_icon.send(TrayCommand::Show);
            ctx_icon.request_repaint();
        }
    }));

    let ctx_menu = ctx.clone();
    let min_menu = minimized_flag;
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        if event.id == show_id {
            min_menu.store(false, Ordering::SeqCst);
            restore_window_win32(hwnd_raw);
            let _ = tx.send(TrayCommand::Show);
            ctx_menu.request_repaint();
        } else if event.id == connect_id {
            let _ = tx.send(TrayCommand::QuickConnect);
            ctx_menu.request_repaint();
        } else if event.id == quit_id {
            let _ = tx.send(TrayCommand::Quit);
            if min_menu.load(Ordering::SeqCst) {
                restore_window_win32(hwnd_raw);
            }
            ctx_menu.send_viewport_cmd(egui::ViewportCommand::Close);
            ctx_menu.request_repaint();
        }
    }));

    TrayHandle {
        _tray_icon: tray_icon,
        rx,
    }
}

pub fn hide_to_tray(hwnd_raw: isize, minimized_flag: &AtomicBool) {
    minimized_flag.store(true, Ordering::SeqCst);
    hide_to_tray_win32(hwnd_raw);
}

pub fn show_from_tray(hwnd_raw: isize, minimized_flag: &AtomicBool, ctx: &egui::Context) {
    minimized_flag.store(false, Ordering::SeqCst);
    restore_window_win32(hwnd_raw);
    ctx.request_repaint();
}

#[cfg(windows)]
fn hide_to_tray_win32(hwnd_raw: isize) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
    use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};

    if hwnd_raw != 0 {
        unsafe {
            ShowWindow(hwnd_raw as HWND, SW_HIDE);
            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), -1isize as usize, -1isize as usize);
        }
    }
}

#[cfg(not(windows))]
fn hide_to_tray_win32(_hwnd_raw: isize) {}

#[cfg(windows)]
fn restore_window_win32(hwnd_raw: isize) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetForegroundWindow, ShowWindow, SW_RESTORE,
    };

    if hwnd_raw != 0 {
        unsafe {
            let hwnd = hwnd_raw as HWND;
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        }
    }
}

#[cfg(not(windows))]
fn restore_window_win32(_hwnd_raw: isize) {}

/// Generates a 32x32 RGBA StellarNG emblem: obsidian disc (#0B0F19), gold ring (#D4AF37), cyan star (#00E5FF).
pub fn build_stellar_icon() -> Icon {
    let size: u32 = 32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let center = 15.5_f32;

    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let dist = (dx * dx + dy * dy).sqrt();
            let idx = ((y * size + x) * 4) as usize;

            if dist <= 14.5 {
                // Default obsidian fill #0B0F19
                let mut r = 11u8;
                let mut g = 15u8;
                let mut b = 25u8;
                let a = 255u8;

                // Gold outer ring #D4AF37
                if (11.5..=14.0).contains(&dist) {
                    r = 212;
                    g = 175;
                    b = 55;
                }

                // 4-point cyan star #00E5FF at center
                let ax = dx.abs();
                let ay = dy.abs();
                let star = (ax * 1.4 + ay * 0.45 < 7.5 && ay < 3.5)
                    || (ay * 1.4 + ax * 0.45 < 7.5 && ax < 3.5)
                    || (dist < 3.0);
                if star {
                    r = 0;
                    g = 229;
                    b = 255;
                }

                rgba[idx] = r;
                rgba[idx + 1] = g;
                rgba[idx + 2] = b;
                rgba[idx + 3] = a;
            }
        }
    }

    Icon::from_rgba(rgba, size, size).expect("valid 32x32 RGBA icon")
}

/// Also returns raw RGBA bytes + dimensions for eframe ViewportBuilder::with_icon.
pub fn build_window_icon_rgba() -> (Vec<u8>, u32, u32) {
    let size: u32 = 32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let center = 15.5_f32;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let dist = (dx * dx + dy * dy).sqrt();
            let idx = ((y * size + x) * 4) as usize;
            if dist <= 14.5 {
                let mut r = 11u8;
                let mut g = 15u8;
                let mut b = 25u8;
                if (11.5..=14.0).contains(&dist) {
                    r = 212;
                    g = 175;
                    b = 55;
                }
                let ax = dx.abs();
                let ay = dy.abs();
                if (ax * 1.4 + ay * 0.45 < 7.5 && ay < 3.5)
                    || (ay * 1.4 + ax * 0.45 < 7.5 && ax < 3.5)
                    || (dist < 3.0)
                {
                    r = 0;
                    g = 229;
                    b = 255;
                }
                rgba[idx] = r;
                rgba[idx + 1] = g;
                rgba[idx + 2] = b;
                rgba[idx + 3] = 255;
            }
        }
    }
    (rgba, size, size)
}
