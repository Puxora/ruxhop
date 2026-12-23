use tauri::{AppHandle, Manager};

pub fn focus(app: &AppHandle) {
    show_main_window(app, false);
}

pub fn restore_hidden(app: &AppHandle) {
    show_main_window(app, true);
}

fn show_main_window(app: &AppHandle, only_if_hidden: bool) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(w) = handle.get_webview_window("main") else {
            return;
        };
        let minimized = w.is_minimized().unwrap_or(false);
        if only_if_hidden && w.is_visible().unwrap_or(false) && !minimized {
            return;
        }
        if minimized {
            let _ = w.unminimize();
        }
        let _ = w.show();
        let _ = w.set_focus();
    });
}

fn should_hide_on_toggle(visible: bool, minimized: bool, focused: bool) -> bool {
    visible && !minimized && focused
}

pub fn toggle(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(w) = handle.get_webview_window("main") else {
            return;
        };
        let visible = w.is_visible().unwrap_or(false);
        let minimized = w.is_minimized().unwrap_or(false);
        let focused = w.is_focused().unwrap_or(false);
        if should_hide_on_toggle(visible, minimized, focused) {
            let _ = w.hide();
            return;
        }
        if minimized {
            let _ = w.unminimize();
        }
        let _ = w.show();
        let _ = w.set_focus();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_hides_only_when_visible_unminimized_and_focused() {
        assert!(should_hide_on_toggle(true, false, true));
        assert!(!should_hide_on_toggle(true, false, false));
        assert!(!should_hide_on_toggle(true, true, true));
        assert!(!should_hide_on_toggle(false, false, false));
        assert!(!should_hide_on_toggle(false, false, true));
    }
}
