//! System tray icon and menu (PRP `notifications`, PR B, spike S4).
//!
//! `tray-icon` needs a message loop on the thread that creates the icon: that
//! is the main thread, which winit pumps. The icon lives in a thread-local for
//! the whole run; menu clicks go to the app through `notify::send_tray`.

use std::cell::RefCell;

use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::notify::{TrayCmd, send_tray};

const ICON_RGBA: &[u8] = include_bytes!("../assets/dayflow-64.rgba");

thread_local! {
    static TRAY: RefCell<Option<TrayIcon>> = const { RefCell::new(None) };
}

/// Creates the tray icon; `Err` means "no tray", and the app then never hides.
pub fn create() -> Result<(), String> {
    let open = MenuItem::new("Mở Dayflow", true, None);
    let pause = MenuItem::new("Tắt nhắc 1 giờ", true, None);
    let quit = MenuItem::new("Thoát", true, None);
    let menu = Menu::new();
    menu.append_items(&[&open, &pause, &PredefinedMenuItem::separator(), &quit])
        .map_err(|e| e.to_string())?;
    let (open_id, pause_id, quit_id) = (open.id().clone(), pause.id().clone(), quit.id().clone());
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
        if e.id == open_id {
            send_tray(TrayCmd::Open);
        } else if e.id == pause_id {
            send_tray(TrayCmd::Pause);
        } else if e.id == quit_id {
            send_tray(TrayCmd::Quit);
        }
    })));
    TrayIconEvent::set_event_handler(Some(|e: TrayIconEvent| match e {
        TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        }
        | TrayIconEvent::DoubleClick { .. } => send_tray(TrayCmd::Open),
        _ => {}
    }));
    let icon = Icon::from_rgba(ICON_RGBA.to_vec(), 64, 64).map_err(|e| e.to_string())?;
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("Dayflow")
        .with_icon(icon)
        .build()
        .map_err(|e| e.to_string())?;
    TRAY.with(|t| *t.borrow_mut() = Some(tray));
    Ok(())
}

/// Drops the tray icon, which removes it from the notification area.
pub fn destroy() {
    TRAY.with(|t| *t.borrow_mut() = None);
}
