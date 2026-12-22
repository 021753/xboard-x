use crate::settings::{get_settings, AppSettings};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Runtime};

const TRAY_ID: &str = "xb-tray";

pub fn setup_tray<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let enabled = get_settings().map(|s| s.tray_enabled).unwrap_or(true);
    if !enabled {
        return Ok(());
    }
    if app.tray_by_id(TRAY_ID).is_some() {
        return Ok(());
    }

    let show = MenuItem::with_id(app, "tray_show", "显示窗口", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "tray_quit", "退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &PredefinedMenuItem::separator(app)?, &quit])?;
    let Some(icon) = app.default_window_icon().cloned() else {
        eprintln!("无法加载托盘图标，跳过托盘");
        return Ok(());
    };
    let _tray = TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip("Xboard")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "tray_show" => show_main_window(app),
            "tray_quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

pub fn apply_tray<R: Runtime>(app: &AppHandle<R>) {
    let enabled = get_settings().map(|s| s.tray_enabled).unwrap_or(true);
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_visible(enabled);
        if !enabled {
            show_main_window(app);
        }
        return;
    }
    if enabled {
        if let Err(e) = setup_tray(app) {
            eprintln!("托盘初始化失败: {e}");
        }
    }
}

pub fn show_main_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

pub fn handle_close_event<R: Runtime>(
    window: &tauri::Window<R>,
    settings: &AppSettings,
) -> bool {
    if settings.tray_enabled && (settings.close_to_tray || settings.minimize_to_tray) {
        let _ = window.hide();
        return true;
    }
    false
}

pub fn load_tray_settings() -> AppSettings {
    get_settings().unwrap_or_default()
}
