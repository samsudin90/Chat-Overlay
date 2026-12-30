mod chat;
mod overlay;
mod settings;
mod youtube;
use chat::{Session, Shared, View};
use settings::Settings;
use std::{sync::Mutex, time::Duration};
use tauri::{
    menu::MenuBuilder, tray::TrayIconBuilder, AppHandle, Emitter, Manager, PhysicalPosition,
    PhysicalSize, WebviewWindow, WindowEvent,
};
fn private(a: &AppHandle) -> WebviewWindow {
    a.get_webview_window("private").unwrap()
}
fn fit(w: &WebviewWindow, b: (i32, i32, u32, u32)) -> tauri::Result<()> {
    let monitors = w.available_monitors()?;
    let (x, y, width, height) = b;
    if let Some(m) = monitors
        .iter()
        .find(|m| {
            let r = m.work_area();
            x >= r.position.x
                && y >= r.position.y
                && x < r.position.x + r.size.width as i32
                && y < r.position.y + r.size.height as i32
        })
        .or(monitors.first())
    {
        let r = m.work_area();
        let width = width.clamp(220, r.size.width.max(220));
        let height = height.clamp(130, r.size.height.max(130));
        let px = x.clamp(
            r.position.x,
            r.position.x + r.size.width.saturating_sub(width) as i32,
        );
        let py = y.clamp(
            r.position.y,
            r.position.y + r.size.height.saturating_sub(height) as i32,
        );
        let size = PhysicalSize::new(width, height);
        let pos = PhysicalPosition::new(px, py);
        if w.outer_size()? != size {
            w.set_size(size)?
        }
        if w.outer_position()? != pos {
            w.set_position(pos)?
        }
    }
    Ok(())
}
fn geometry(w: &WebviewWindow) -> tauri::Result<(i32, i32, u32, u32)> {
    let p = w.outer_position()?;
    let d = w.outer_size()?;
    Ok((p.x, p.y, d.width, d.height))
}
fn control(w: &WebviewWindow) -> Result<(), String> {
    if w.label() == "main" {
        Ok(())
    } else {
        Err("Akses ditolak".into())
    }
}
#[tauri::command]
fn snapshot(window: WebviewWindow, s: tauri::State<Shared>) -> Result<View, String> {
    let mut v = s.1.borrow().clone();
    if window.label() != "main" {
        v.settings = Settings::default();
        v.url.clear();
        v.choices.clear();
    }
    Ok(v)
}
fn toggle(a: &AppHandle, k: &str, on: bool) -> Result<(), String> {
    let w = private(a);
    match k {
        "locked" => w.set_ignore_cursor_events(on),
        "visible" if on => geometry(&w).and_then(|b| fit(&w, b)).and_then(|_| w.show()),
        "visible" => w.hide(),
        "top" => w.set_always_on_top(on),
        "broadcast" | "ten" => Ok(()),
        _ => return Err("Opsi tidak dikenal".into()),
    }
    .map_err(|e| e.to_string())?;
    let shared = a.state::<Shared>();
    if k == "broadcast" && on && shared.1.borrow().url.is_empty() {
        let dir = a.path().app_config_dir().map_err(|e| e.to_string())?;
        let url=overlay::serve(shared.1.subscribe(),&dir).map_err(|err|match err.kind(){
            std::io::ErrorKind::AddrInUse=>"Port OBS sedang dipakai. Tutup aplikasi lain yang memakai port ini, lalu aktifkan lagi.",
            _=>"Tidak bisa membaca atau menyimpan konfigurasi OBS. Periksa obs.json di folder pengaturan."
        })?;
        shared.change(|s| s.view.url = url);
    }
    let mut result = Ok(());
    a.state::<Shared>().change(|s| {
        match k {
            "top" => s.view.settings.top = on,
            "locked" => s.view.locked = on,
            "visible" => s.view.visible = on,
            "broadcast" => s.view.broadcast = on,
            "ten" => {
                s.view.settings.limit = if on { 10 } else { 5 };
                s.trim()
            }
            _ => (),
        }
        if matches!(k, "top" | "ten") {
            result = s.view.settings.save(a)
        }
    });
    result
}
#[tauri::command]
fn option(window: WebviewWindow, k: String, on: bool) -> Result<(), String> {
    control(&window)?;
    toggle(window.app_handle(), &k, on)
}
#[tauri::command]
fn run(
    window: WebviewWindow,
    action: String,
    handle: String,
    video: String,
    key: String,
) -> Result<(), String> {
    control(&window)?;
    let a = window.app_handle().clone();
    let shared = a.state::<Shared>();
    if action == "stop" {
        shared.change(Session::reset);
        return Ok(());
    }
    let demo = matches!(action.as_str(), "demo" | "burst");
    if !demo && action != "connect" {
        return Err("Aksi tidak dikenal".into());
    }
    if !shared.1.borrow().visible {
        toggle(&a, "visible", true)?
    }
    shared.change(|s| {
        let target = (handle.clone(), video.clone());
        if !demo
            && key.is_empty()
            && s.target.as_ref() == Some(&target)
            && matches!(
                s.view.status.as_str(),
                "discovering" | "connecting" | "connected" | "reconnecting"
            )
        {
            return;
        }
        s.reset();
        s.target = Some(target);
        let g = s.generation;
        let app = a.clone();
        s.view.feed.demo = demo;
        s.status(if demo { "demo" } else { "discovering" }, "");
        s.job = Some(tauri::async_runtime::spawn(async move {
            if demo {
                chat::demo(app, g, action == "burst").await
            } else {
                youtube::start(app, g, handle, video, key).await
            }
        }));
    });
    Ok(())
}
fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![snapshot, option, run])
        .setup(|app| {
            let a = app.handle().clone();
            let w = private(&a);
            let settings = Settings::load(&a);
            w.set_always_on_top(settings.top)?;
            let mut b = geometry(&w)?;
            b.0 += 60;
            b.1 += 60;
            fit(&w, settings.bounds.unwrap_or(b))?;
            let mut session = Session::default();
            session.avatars = chat::avatars::Avatars::load(a.path().app_config_dir()?);
            session.view.settings = settings;
            session.status("idle", "");
            let (tx, mut rx) = tokio::sync::watch::channel(session.view.clone());
            session.view.url =
                overlay::serve(rx.clone(), &a.path().app_config_dir()?).unwrap_or_default();
            tx.send_replace(session.view.clone());
            app.manage(Shared(Mutex::new(session), tx));
            let emit = a.clone();
            tauri::async_runtime::spawn(async move {
                while rx.changed().await.is_ok() {
                    let mut v = rx.borrow_and_update().clone();
                    let _ = emit.emit_to("main", "main-view", &v);
                    v.settings = Settings::default();
                    v.url.clear();
                    v.choices.clear();
                    let _ = emit.emit_to("private", "private-view", &v);
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            });
            let menu = MenuBuilder::new(app)
                .text("main", "Buka Lalat Chat")
                .text("unlock", "Unlock PRIVATE")
                .text("exit", "Keluar")
                .build()?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .on_menu_event(|a, e| match e.id.as_ref() {
                    "main" => {
                        let w = a.get_webview_window("main").unwrap();
                        let _ = w.unminimize();
                        let _ = w.set_focus();
                    }
                    "unlock" => {
                        let _ = toggle(a, "locked", false);
                        let _ = toggle(a, "visible", true);
                    }
                    "exit" => a.exit(0),
                    _ => (),
                })
                .build(app)?;
            let (tx, mut rx) = tokio::sync::watch::channel(());
            w.on_window_event(move |e| match e {
                WindowEvent::Moved(_)
                | WindowEvent::Resized(_)
                | WindowEvent::ScaleFactorChanged { .. } => {
                    tx.send_replace(());
                }
                WindowEvent::CloseRequested { api, .. } => api.prevent_close(),
                _ => (),
            });
            tauri::async_runtime::spawn(async move {
                loop {
                    let changed = tokio::time::timeout(Duration::from_secs(5), rx.changed()).await;
                    if matches!(changed, Ok(Err(_))) {
                        break;
                    }
                    if changed.is_ok() {
                        tokio::time::sleep(Duration::from_millis(350)).await;
                        if rx.has_changed().unwrap_or(false) {
                            continue;
                        }
                    }
                    if let Ok(b) = geometry(&w) {
                        let _ = fit(&w, b);
                        let shared = a.state::<Shared>();
                        if shared.1.borrow().settings.bounds != Some(b) {
                            shared.change(|s| {
                                s.view.settings.bounds = Some(b);
                                let _ = s.view.settings.save(&a);
                            });
                        }
                    }
                }
            });
            Ok(())
        })
        .on_window_event(|w, e| {
            if w.label() == "main" && matches!(e, WindowEvent::CloseRequested { .. }) {
                w.app_handle().exit(0)
            }
        })
        .run(tauri::generate_context!())
        .expect("Gagal membuka Lalat Chat")
}
