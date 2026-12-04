#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

//! Utortment: navegador ligero. La ventana, las pestañas, los marcadores y los ajustes son
//! de Rust (tao + wry). Las páginas web las muestra WebView2, el motor de Edge que ya trae
//! Windows, así que los sitios funcionan igual que en cualquier navegador moderno.
//!
//! Diseño: una ventana con una "barra" (HTML) arriba y una vista web por pestaña debajo.
//! La barra y las páginas internas hablan con Rust por mensajes (ipc). Las páginas web
//! solo pueden mandar atajos de teclado, nunca comandos.

mod iconart;
mod pages;
mod store;
mod urlbar;

use serde_json::{json, Value};
use std::path::PathBuf;
use std::io::{Read, Write};
use std::sync::{Arc, Mutex, atomic::{AtomicBool, AtomicU64, Ordering}};
use std::process::Command;
use std::time::{Duration, Instant};
use store::{Bookmark, HistoryItem, Session, Settings};
use tao::dpi::LogicalSize;
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Icon, Window, WindowBuilder};
use wry::dpi::{PhysicalPosition, PhysicalSize};
use wry::{NewWindowResponse, PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder};

const INTERNAL: &str = "utortment://";
static NEXT_DOWNLOAD_ID: AtomicU64 = AtomicU64::new(1);

/// (x, y, ancho, alto) en píxeles físicos
type Px = (i32, i32, u32, u32);

#[derive(Debug)]
enum Ev {
    /// Mensaje de la barra superior
    Chrome(String),
    /// Mensaje de una página interna (id de pestaña, texto)
    Page(u64, String),
    /// Atajo de teclado pulsado dentro de una página web
    Hotkey(String),
    Title(u64, String),
    /// (pestaña, dirección, ¿ya terminó de cargar?)
    Nav(u64, String, bool),
    NewTab(String),
    Toast(String),
    DownloadStarted(u64, String, PathBuf),
    DownloadProgress(u64, u64, Option<u64>, u64),
    DownloadFinished(u64, String, PathBuf, bool, bool),
}

enum Kind {
    Web(String),
    Internal(String),
}

fn rect(p: Px) -> Rect {
    Rect {
        position: PhysicalPosition::new(p.0, p.1).into(),
        size: PhysicalSize::new(p.2, p.3).into(),
    }
}

/// Devuelve (zona de la barra, zona de la página) en píxeles físicos.
fn layout_px(window: &Window, s: &Settings) -> (Px, Px) {
    let size = window.inner_size();
    let sf = window.scale_factor();
    let logical = 80.0 + if s.bookmarks_bar { 30.0 } else { 0.0 };
    let ch = ((logical * sf).round() as u32).min(size.height);
    let w = size.width.max(1);
    let h = size.height.saturating_sub(ch).max(1);
    ((0, 0, w, ch), (0, ch as i32, w, h))
}

fn make_chrome(
    window: &Window,
    ctx: &mut WebContext,
    proxy: &EventLoopProxy<Ev>,
    s: &Settings,
    private: bool,
    bounds: Px,
) -> wry::Result<WebView> {
    let p = proxy.clone();
    let base = if private {
        WebViewBuilder::new()
    } else {
        WebViewBuilder::new_with_web_context(ctx)
    };
    base.with_bounds(rect(bounds))
        .with_incognito(private)
        .with_background_color(pages::bg_rgba(&s.theme))
        .with_html(pages::chrome_html(&s.theme, &s.accent))
        .with_ipc_handler(move |req| {
            let _ = p.send_event(Ev::Chrome(req.body().clone()));
        })
        // La barra nunca debe navegar a una web.
        .with_navigation_handler(|u| !(u.starts_with("http://") || u.starts_with("https://")))
        .with_new_window_req_handler(|_u, _f| NewWindowResponse::Deny)
        .with_devtools(false)
        .build_as_child(window)
}

#[allow(clippy::too_many_arguments)]
fn make_view(
    window: &Window,
    ctx: &mut WebContext,
    proxy: &EventLoopProxy<Ev>,
    id: u64,
    kind: Kind,
    bounds: Px,
    private: bool,
    visible: bool,
    bg: (u8, u8, u8, u8),
    download_cancellations: Arc<Mutex<std::collections::HashMap<u64, Arc<AtomicBool>>>>,
) -> wry::Result<WebView> {
    let base = if private {
        WebViewBuilder::new()
    } else {
        WebViewBuilder::new_with_web_context(ctx)
    };
    let mut b = base
        .with_bounds(rect(bounds))
        .with_visible(visible)
        .with_incognito(private);
    match kind {
        Kind::Internal(html) => {
            let p = proxy.clone();
            b = b
                .with_html(html)
                .with_background_color(bg)
                .with_devtools(false)
                .with_ipc_handler(move |req| {
                    let _ = p.send_event(Ev::Page(id, req.body().clone()));
                })
                // Las páginas internas no navegan: todo pasa por comandos.
                .with_navigation_handler(|u| !(u.starts_with("http://") || u.starts_with("https://")))
                .with_new_window_req_handler(|_u, _f| NewWindowResponse::Deny);
        }
        Kind::Web(url) => {
            let p1 = proxy.clone();
            let p2 = proxy.clone();
            let p3 = proxy.clone();
            let p4 = proxy.clone();
            b = b
                .with_url(url)
                .with_initialization_script(&pages::hotkeys_web())
                .with_devtools(true)
                .with_ipc_handler(move |req| {
                    // Solo se aceptan atajos de teclado; cualquier otra cosa se ignora.
                    if let Some(n) = req.body().strip_prefix("hk:") {
                        let _ = p1.send_event(Ev::Hotkey(n.to_string()));
                    }
                })
                .with_document_title_changed_handler(move |t| {
                    let _ = p2.send_event(Ev::Title(id, t));
                })
                .with_on_page_load_handler(move |ev, u| {
                    let fin = matches!(ev, PageLoadEvent::Finished);
                    let _ = p3.send_event(Ev::Nav(id, u, fin));
                })
                // window.open / target=_blank: se abre como pestaña nueva.
                .with_new_window_req_handler(move |u, _f| {
                    let _ = p4.send_event(Ev::NewTab(u));
                    NewWindowResponse::Deny
                })
                // Las webs no pueden llevarte a archivos de tu PC.
                .with_navigation_handler(|u| !u.to_ascii_lowercase().starts_with("file:"))
                .with_download_started_handler({
                    let p = proxy.clone();
                    let cancellations = download_cancellations.clone();
                    move |url, suggested_path| {
                        // Intercepta el evento de WebView2 y realiza una descarga HTTP por streaming,
                        // con lectura por bloques, progreso y cancelación real.
                        let id = NEXT_DOWNLOAD_ID.fetch_add(1, Ordering::Relaxed);
                        let dir = download_dir();
                        if std::fs::create_dir_all(&dir).is_err() { return false; }
                        let name = suggested_path.file_name()
                            .filter(|n| !n.is_empty())
                            .map(|n| n.to_os_string())
                            .unwrap_or_else(|| std::ffi::OsString::from("descarga"));
                        let target = unique_download_path(&dir, name);
                        *suggested_path = target.clone();
                        let _ = p.send_event(Ev::DownloadStarted(id, url.clone(), target.clone()));
                        let worker_proxy = p.clone();
                        let worker_cancellations = cancellations.clone();
                        let cancel_flag = Arc::new(AtomicBool::new(false));
                        if let Ok(mut map) = cancellations.lock() { map.insert(id, cancel_flag.clone()); }
                        std::thread::spawn(move || {
                            let mut ok = false;
                            let mut cancelled = false;
                            let mut total = None;
                            let mut received = 0u64;
                            let mut last_report = Instant::now();
                            let mut last_bytes = 0u64;
                            let mut speed = 0u64;
                            let result = (|| -> Result<(), Box<dyn std::error::Error>> {
                                let client = reqwest::blocking::Client::builder()
                                    .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/120 Safari/537.36")
                                    .redirect(reqwest::redirect::Policy::limited(10))
                                    .build()?;
                                let mut response = client.get(&url)
                                    .header(reqwest::header::ACCEPT, "*/*")
                                    .send()?;
                                if !response.status().is_success() {
                                    return Err(std::io::Error::new(std::io::ErrorKind::Other, format!("Servidor respondió {}", response.status())).into());
                                }
                                total = response.content_length();
                                let mut file = std::fs::File::create(&target)?;
                                let mut buffer = [0u8; 64 * 1024];
                                loop {
                                    if cancel_flag.load(Ordering::Relaxed) {
                                        cancelled = true;
                                        return Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "Cancelada por el usuario").into());
                                    }
                                    let n = response.read(&mut buffer)?;
                                    if n == 0 { break; }
                                    file.write_all(&buffer[..n])?;
                                    received += n as u64;
                                    if last_report.elapsed() >= Duration::from_millis(250) {
                                        let secs = last_report.elapsed().as_secs_f64().max(0.001);
                                        speed = ((received - last_bytes) as f64 / secs) as u64;
                                        last_bytes = received;
                                        last_report = Instant::now();
                                        let _ = worker_proxy.send_event(Ev::DownloadProgress(id, received, total, speed));
                                    }
                                }
                                file.flush()?;
                                Ok(())
                            })();
                            if result.is_ok() {
                                ok = true;
                            }
                            let _ = worker_proxy.send_event(Ev::DownloadProgress(id, received, total, 0));
                            if cancelled { let _ = std::fs::remove_file(&target); }
                            if let Ok(mut map) = worker_cancellations.lock() { map.remove(&id); }
                            let _ = worker_proxy.send_event(Ev::DownloadFinished(id, url, target, ok, cancelled));
                        });
                        false
                    }
                });
        }
    }
    b.build_as_child(window)
}

fn download_dir() -> PathBuf {
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        return PathBuf::from(profile).join("Downloads");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join("Downloads");
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")).join("Downloads")
}

fn unique_download_path(dir: &std::path::Path, name: std::ffi::OsString) -> PathBuf {
    let original = PathBuf::from(name.clone());
    let stem = original.file_stem().unwrap_or_default().to_string_lossy();
    let ext = original.extension().map(|e| e.to_string_lossy().to_string());
    let mut candidate = dir.join(&name);
    let mut n = 1u32;
    while candidate.exists() {
        let filename = match &ext {
            Some(ext) if !ext.is_empty() => format!("{stem} ({n}).{ext}"),
            _ => format!("{stem} ({n})"),
        };
        candidate = dir.join(filename);
        n += 1;
    }
    candidate
}

fn open_download(path: &std::path::Path, reveal: bool) {
    #[cfg(target_os = "windows")]
    {
        if reveal {
            let _ = Command::new("explorer.exe")
                .arg(format!("/select,{}", path.to_string_lossy()))
                .spawn();
        } else {
            let path_text = path.to_string_lossy().to_string();
            let _ = Command::new("cmd")
                .args(["/C", "start", "", path_text.as_str()])
                .spawn();
        }
    }
    #[cfg(target_os = "macos")]
    {
        let target = if reveal { path.parent().unwrap_or(path) } else { path };
        let _ = Command::new("open").arg(target).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let target = if reveal { path.parent().unwrap_or(path) } else { path };
        let _ = Command::new("xdg-open").arg(target).spawn();
    }
}

fn spawn_private() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).arg("--private").spawn();
    }
}

struct Tab {
    id: u64,
    url: String,
    title: String,
    loading: bool,
    /// None = pestaña dormida (sin motor web, no gasta memoria)
    view: Option<WebView>,
    last_active: Instant,
}

#[derive(Clone, Debug)]
struct DownloadItem {
    id: u64,
    url: String,
    path: PathBuf,
    status: String,
    bytes: u64,
    total: Option<u64>,
    speed: u64,
    started: Instant,
}

struct Browser {
    window: Window,
    proxy: EventLoopProxy<Ev>,
    ctx: WebContext,
    ui: WebView,
    tabs: Vec<Tab>,
    active: usize,
    next_id: u64,
    settings: Settings,
    bookmarks: Vec<Bookmark>,
    history: Vec<HistoryItem>,
    private: bool,
    dirty_hist: bool,
    dirty_session: bool,
    toast: String,
    toast_until: Option<Instant>,
    downloads: Vec<DownloadItem>,
    download_cancellations: Arc<Mutex<std::collections::HashMap<u64, Arc<AtomicBool>>>>,
    next_download_id: u64,
    closed_tabs: Vec<String>,
    zoom_factor: f64,
}

impl Browser {
    fn new(window: Window, proxy: EventLoopProxy<Ev>, private: bool) -> Browser {
        // Borrado de cookies y caché pedido en la sesión anterior (se hace antes de abrir el motor).
        let profile = store::data_dir().join("profile");
        let flag = store::data_dir().join("clear.flag");
        if flag.exists() {
            let _ = std::fs::remove_dir_all(&profile);
            let _ = std::fs::remove_file(&flag);
        }

        let settings: Settings = store::load("settings.json");
        let bookmarks: Vec<Bookmark> = store::load("bookmarks.json");
        let history: Vec<HistoryItem> = if private { Vec::new() } else { store::load("history.json") };
        let mut ctx = WebContext::new(Some(profile));
        let (chrome_px, _) = layout_px(&window, &settings);
        let ui = make_chrome(&window, &mut ctx, &proxy, &settings, private, chrome_px).expect(
            "No se pudo iniciar el motor web. Falta WebView2 o el archivo WebView2Loader.dll junto al .exe",
        );

        let mut b = Browser {
            window,
            proxy,
            ctx,
            ui,
            tabs: Vec::new(),
            active: 0,
            next_id: 1,
            settings,
            bookmarks,
            history,
            private,
            dirty_hist: false,
            dirty_session: false,
            toast: String::new(),
            toast_until: None,
            downloads: Vec::new(),
            download_cancellations: Arc::new(Mutex::new(std::collections::HashMap::new())),
            next_download_id: 1,
            closed_tabs: Vec::new(),
            zoom_factor: 1.0,
        };

        let session: Session = if !private && b.settings.restore_session {
            store::load("session.json")
        } else {
            Session::default()
        };
        if session.tabs.is_empty() {
            let home = b.home_url();
            b.new_tab(&home, true);
        } else {
            // Las pestañas restauradas nacen dormidas: solo la activa carga (arranque rápido, poca memoria).
            for u in &session.tabs {
                b.push_tab(u);
            }
            let a = session.active.min(b.tabs.len() - 1);
            b.activate(a);
        }
        b
    }

    fn home_url(&self) -> String {
        let h = self.settings.homepage.trim();
        if h.starts_with("http://") || h.starts_with("https://") {
            h.to_string()
        } else {
            format!("{INTERNAL}newtab")
        }
    }

    fn make_tab_view(&mut self, id: u64, url: &str, visible: bool) -> Option<WebView> {
        let (_, content_px) = layout_px(&self.window, &self.settings);
        let kind = match urlbar::internal_name(url) {
            Some(name) => {
                let downloads: Vec<Value> = self.downloads.iter().map(|d| json!({
                    "url": d.url,
                    "path": d.path.to_string_lossy(),
                    "name": d.path.file_name().unwrap_or_default().to_string_lossy(),
                    "status": d.status,
                    "id": d.id,
                    "bytes": d.bytes,
                    "total": d.total,
                    "speed": d.speed,
                    "elapsed": d.started.elapsed().as_secs(),
                })).collect();
                let page = pages::internal_page(name, &self.settings, &self.bookmarks, &self.history, &downloads, self.settings.show_download_indicator)
                    .or_else(|| pages::internal_page("newtab", &self.settings, &self.bookmarks, &self.history, &downloads, self.settings.show_download_indicator))
                    .unwrap_or_default();
                Kind::Internal(page)
            }
            None => Kind::Web(url.to_string()),
        };
        let bg = pages::bg_rgba(&self.settings.theme);
        let view = make_view(
            &self.window,
            &mut self.ctx,
            &self.proxy,
            id,
            kind,
            content_px,
            self.private,
            visible,
            bg,
            self.download_cancellations.clone(),
        )
        .ok()?;
        let _ = view.zoom(self.zoom_factor);
        Some(view)
    }

    /// Crea la pestaña (dormida, sin motor web todavía).
    fn push_tab(&mut self, target: &str) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        let title = urlbar::internal_name(target)
            .map(pages::internal_title)
            .unwrap_or("")
            .to_string();
        self.tabs.push(Tab {
            id,
            url: target.to_string(),
            title,
            loading: false,
            view: None,
            last_active: Instant::now(),
        });
        self.tabs.len() - 1
    }

    fn new_tab(&mut self, target: &str, activate: bool) {
        let i = self.push_tab(target);
        if activate {
            self.activate(i);
        } else {
            self.push_state();
        }
    }

    fn activate(&mut self, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        self.active = idx;
        let (_, content_px) = layout_px(&self.window, &self.settings);
        if self.tabs[idx].view.is_none() {
            let id = self.tabs[idx].id;
            let url = self.tabs[idx].url.clone();
            let v = self.make_tab_view(id, &url, true);
            self.tabs[idx].view = v;
        }
        for (i, t) in self.tabs.iter().enumerate() {
            if let Some(v) = &t.view {
                if i == idx {
                    let _ = v.set_bounds(rect(content_px));
                    let _ = v.set_visible(true);
                } else {
                    let _ = v.set_visible(false);
                }
            }
        }
        self.tabs[idx].last_active = Instant::now();
        if let Some(v) = &self.tabs[idx].view {
            let _ = v.focus();
        }
        self.update_window_title();
        self.dirty_session = true;
        self.push_state();
    }

    /// Abre `target` (dirección ya resuelta) en la pestaña `id`.
    fn navigate(&mut self, id: u64, target: &str) {
        let Some(idx) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        let was_internal = self.tabs[idx].url.starts_with(INTERNAL);
        let to_internal = target.starts_with(INTERNAL);
        let reuse = !was_internal && !to_internal && self.tabs[idx].view.is_some();
        self.tabs[idx].url = target.to_string();
        self.tabs[idx].title = urlbar::internal_name(target)
            .map(pages::internal_title)
            .unwrap_or("")
            .to_string();
        self.tabs[idx].loading = !to_internal;
        if reuse {
            if let Some(v) = &self.tabs[idx].view {
                let _ = v.load_url(target);
                let _ = v.focus();
            }
        } else {
            // Cambio entre página interna y web (o recarga de una interna): se rehace la vista.
            self.tabs[idx].view = None;
            if idx == self.active {
                let v = self.make_tab_view(id, target, true);
                self.tabs[idx].view = v;
                if let Some(v) = &self.tabs[idx].view {
                    let _ = v.focus();
                }
            }
        }
        self.dirty_session = true;
        self.update_window_title();
        self.push_state();
    }

    fn close_tab(&mut self, id: u64) {
        let Some(idx) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        let closed_url = self.tabs[idx].url.clone();
        self.closed_tabs.push(closed_url);
        self.closed_tabs.truncate(20);
        self.tabs.remove(idx);
        if self.tabs.is_empty() {
            let home = self.home_url();
            self.new_tab(&home, true);
            return;
        }
        if idx < self.active {
            self.active -= 1;
        } else if idx == self.active {
            self.active = idx.min(self.tabs.len() - 1);
        }
        let a = self.active;
        self.activate(a);
    }

    fn move_tab(&mut self, id: u64, to: usize) {
        let Some(from) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        let active_id = self.tabs.get(self.active).map(|t| t.id);
        let t = self.tabs.remove(from);
        let to = to.min(self.tabs.len());
        self.tabs.insert(to, t);
        if let Some(aid) = active_id {
            if let Some(p) = self.tabs.iter().position(|t| t.id == aid) {
                self.active = p;
            }
        }
        self.dirty_session = true;
        self.push_state();
    }

    fn relayout(&mut self) {
        let (chrome_px, content_px) = layout_px(&self.window, &self.settings);
        let _ = self.ui.set_bounds(rect(chrome_px));
        if let Some(t) = self.tabs.get(self.active) {
            if let Some(v) = &t.view {
                let _ = v.set_bounds(rect(content_px));
            }
        }
    }

    fn update_window_title(&self) {
        let t = self
            .tabs
            .get(self.active)
            .map(|t| if t.title.is_empty() { t.url.clone() } else { t.title.clone() })
            .unwrap_or_default();
        let suffix = if self.private { "Utortment (privado)" } else { "Utortment" };
        self.window.set_title(&format!("{t} - {suffix}"));
    }

    /// Envía a la barra el estado completo (pestañas, marcadores, avisos...).
    fn push_state(&self) {
        let tabs: Vec<Value> = self
            .tabs
            .iter()
            .map(|t| {
                json!({
                    "id": t.id,
                    "title": t.title,
                    "url": t.url,
                    "loading": t.loading,
                    "sleeping": t.view.is_none(),
                })
            })
            .collect();
        let active_id = self.tabs.get(self.active).map(|t| t.id).unwrap_or(0);
        let cur = self
            .tabs
            .get(self.active)
            .map(|t| t.url.clone())
            .unwrap_or_default();
        let bar: Vec<Value> = self
            .bookmarks
            .iter()
            .take(14)
            .map(|b| json!({ "title": b.title, "url": b.url }))
            .collect();
        let downloads: Vec<Value> = self.downloads.iter().rev().map(|d| {
            json!({
                "url": d.url,
                "path": d.path.to_string_lossy(),
                "name": d.path.file_name().unwrap_or_default().to_string_lossy(),
                "status": d.status,
                "id": d.id,
                "bytes": d.bytes,
                "total": d.total,
                "speed": d.speed,
                "elapsed": d.started.elapsed().as_secs(),
            })
        }).collect();
        let st = json!({
            "tabs": tabs,
            "downloads": downloads,
            "show_download_indicator": self.settings.show_download_indicator,
            "active": active_id,
            "bookmarked": self.bookmarks.iter().any(|b| b.url == cur),
            "private": self.private,
            "bar": bar,
            "show_bar": self.settings.bookmarks_bar,
            "toast": self.toast,
        });
        let _ = self
            .ui
            .evaluate_script(&format!("window.__state&&window.__state({});", st));
    }

    fn show_toast(&mut self, msg: &str) {
        self.toast = msg.to_string();
        self.toast_until = Some(Instant::now() + Duration::from_secs(3));
        self.push_state();
    }

    fn toggle_bookmark(&mut self) {
        let (url, title) = match self.tabs.get(self.active) {
            Some(t) => (t.url.clone(), t.title.clone()),
            None => return,
        };
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            self.show_toast("Solo se pueden marcar páginas web");
            return;
        }
        let title = if title.is_empty() { url.clone() } else { title };
        if let Some(p) = self.bookmarks.iter().position(|b| b.url == url) {
            self.bookmarks.remove(p);
            self.show_toast("Marcador quitado");
        } else {
            self.bookmarks.insert(0, Bookmark { title, url });
            self.show_toast("Marcador guardado");
        }
        store::save("bookmarks.json", &self.bookmarks);
    }

    /// Abre una página interna; si ya hay una pestaña con ella, la recarga y la muestra.
    fn open_page(&mut self, name: &str) {
        let url = format!("{INTERNAL}{name}");
        if let Some(i) = self.tabs.iter().position(|t| t.url == url) {
            self.tabs[i].view = None;
            self.activate(i);
        } else {
            self.new_tab(&url, true);
        }
    }

    fn reload_active(&mut self) {
        let a = self.active;
        let (id, url, loading) = match self.tabs.get(a) {
            Some(t) => (t.id, t.url.clone(), t.loading),
            None => return,
        };
        if url.starts_with(INTERNAL) {
            self.navigate(id, &url);
            return;
        }
        if let Some(v) = self.tabs[a].view.as_ref() {
            if loading {
                let _ = v.evaluate_script("window.stop()");
            } else {
                let _ = v.reload();
            }
        }
        if loading {
            self.tabs[a].loading = false;
            self.push_state();
        }
    }

    fn set_setting(&mut self, key: &str, val: &Value) {
        let old_bar = self.settings.bookmarks_bar;
        match key {
            "theme" => {
                if let Some(s) = val.as_str() {
                    if s == "dark" || s == "light" {
                        self.settings.theme = s.to_string();
                    }
                }
            }
            "accent" => {
                if let Some(s) = val.as_str() {
                    if store::valid_hex(s) {
                        self.settings.accent = s.to_string();
                    }
                }
            }
            "search" => {
                if let Some(s) = val.as_str() {
                    if urlbar::ENGINES.iter().any(|e| e.0 == s) {
                        self.settings.search = s.to_string();
                    }
                }
            }
            "homepage" => {
                if let Some(s) = val.as_str() {
                    let s = s.trim();
                    if s.is_empty() || s.starts_with("http://") || s.starts_with("https://") {
                        self.settings.homepage = s.to_string();
                    }
                }
            }
            "sleep_minutes" => {
                if let Some(n) = val.as_u64() {
                    self.settings.sleep_minutes = n.min(1440) as u32;
                }
            }
            "restore_session" => {
                if let Some(b) = val.as_bool() {
                    self.settings.restore_session = b;
                }
            }
            "bookmarks_bar" => {
                if let Some(b) = val.as_bool() {
                    self.settings.bookmarks_bar = b;
                }
            }
            _ => return,
        }
        store::save("settings.json", &self.settings);

        // Tema y color al instante, en la barra y en las páginas internas abiertas.
        let css = pages::vars_css(&self.settings.theme, &self.settings.accent);
        let js = format!("applyVars({});", Value::String(css));
        let _ = self.ui.evaluate_script(&js);
        for t in &self.tabs {
            if t.url.starts_with(INTERNAL) {
                if let Some(v) = &t.view {
                    let _ = v.evaluate_script(&js);
                }
            }
        }
        if old_bar != self.settings.bookmarks_bar {
            self.relayout();
        }
        self.push_state();
    }

    fn record_history(&mut self, i: usize) {
        if self.private {
            return;
        }
        let (url, title) = (self.tabs[i].url.clone(), self.tabs[i].title.clone());
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return;
        }
        if self.history.first().map(|h| h.url == url).unwrap_or(false) {
            return;
        }
        self.history.insert(
            0,
            HistoryItem { title, url, time: store::now_secs() },
        );
        self.history.truncate(1000);
        self.dirty_hist = true;
    }

    fn command(&mut self, v: &Value, src: Option<u64>) {
        let cmd = v["cmd"].as_str().unwrap_or("").to_string();
        let active_id = self.tabs.get(self.active).map(|t| t.id).unwrap_or(0);
        let target_id = src.unwrap_or(active_id);
        match cmd.as_str() {
            "ready" => self.push_state(),
            "go" => {
                let t = urlbar::resolve_input(v["text"].as_str().unwrap_or(""), &self.settings.search);
                self.navigate(target_id, &t);
            }
            "open" => {
                let t = urlbar::resolve_input(v["text"].as_str().unwrap_or(""), &self.settings.search);
                self.new_tab(&t, true);
            }
            "newtab" => {
                let h = self.home_url();
                self.new_tab(&h, true);
            }
            "close" => {
                if let Some(id) = v["id"].as_u64() {
                    self.close_tab(id);
                }
            }
            "switch" => {
                if let Some(id) = v["id"].as_u64() {
                    if let Some(i) = self.tabs.iter().position(|t| t.id == id) {
                        self.activate(i);
                    }
                }
            }
            "move" => {
                if let (Some(id), Some(to)) = (v["id"].as_u64(), v["to"].as_u64()) {
                    self.move_tab(id, to as usize);
                }
            }
            "back" => {
                if let Some(view) = self.tabs.get(self.active).and_then(|t| t.view.as_ref()) {
                    let _ = view.go_back();
                }
            }
            "forward" => {
                if let Some(view) = self.tabs.get(self.active).and_then(|t| t.view.as_ref()) {
                    let _ = view.go_forward();
                }
            }
            "reload" => self.reload_active(),
            "home" => {
                let h = self.home_url();
                self.navigate(active_id, &h);
            }
            "bookmark" => self.toggle_bookmark(),
            "page" => {
                let n = v["name"].as_str().unwrap_or("newtab").to_string();
                self.open_page(&n);
            }
            "private" => spawn_private(),
            "downloads" => self.open_page("downloads"),
            "cancel_download" => {
                if let Some(id) = v["id"].as_u64() {
                    if let Ok(map) = self.download_cancellations.lock() {
                        if let Some(flag) = map.get(&id) { flag.store(true, Ordering::Relaxed); }
                    }
                }
            }
            "toggle_download_indicator" => {
                self.settings.show_download_indicator = !self.settings.show_download_indicator;
                store::save("settings.json", &self.settings);
                self.push_state();
            }
            "clear_downloads" => {
                let before = self.downloads.len();
                self.downloads.retain(|d| d.status == "Descargando");
                let kept = self.downloads.len();
                if let Ok(mut map) = self.download_cancellations.lock() {
                    map.retain(|id, _| self.downloads.iter().any(|d| d.id == *id));
                }
                self.refresh_downloads_page();
                self.show_toast(if before == kept { "No hay descargas finalizadas para quitar" } else { "Lista limpiada; las descargas en curso se conservaron" });
            }
            "remove_download" => {
                if let Some(id) = v["id"].as_u64() {
                    self.downloads.retain(|d| d.id != id || d.status == "Descargando");
                    if let Ok(mut map) = self.download_cancellations.lock() { map.remove(&id); }
                    self.refresh_downloads_page();
                    self.show_toast("Descarga quitada de la lista");
                }
            }
            "open_download" | "show_download" => {
                if let Some(path) = v["path"].as_str() {
                    open_download(std::path::Path::new(path), cmd == "show_download");
                }
            }
            "find" => {
                let q = v["text"].as_str().unwrap_or("");
                if let Some(view) = self.tabs.get(self.active).and_then(|t| t.view.as_ref()) {
                    let value = Value::String(q.to_string());
                    let js = format!("window.find({}, false, false, true, false, false, false);", value);
                    let _ = view.evaluate_script(&js);
                }
            }
            "hotkey" => {
                let n = v["name"].as_str().unwrap_or("").to_string();
                self.hotkey(&n);
            }
            "set" => {
                let k = v["key"].as_str().unwrap_or("").to_string();
                self.set_setting(&k, &v["value"]);
            }
            "bm_del" => {
                if let Some(u) = v["url"].as_str() {
                    self.bookmarks.retain(|b| b.url != u);
                    store::save("bookmarks.json", &self.bookmarks);
                    self.push_state();
                }
            }
            "hist_clear" => {
                self.history.clear();
                self.dirty_hist = true;
                self.show_toast("Historial borrado");
            }
            "clear_data" => {
                let _ = std::fs::create_dir_all(store::data_dir());
                let _ = std::fs::write(store::data_dir().join("clear.flag"), "1");
                self.show_toast("Cookies y caché: se borrarán al reiniciar");
            }
            _ => {}
        }
    }

    fn hotkey(&mut self, name: &str) {
        let n = self.tabs.len();
        if let Some(index) = name.strip_prefix("tab_").and_then(|s| s.parse::<usize>().ok()) {
            if index > 0 && index <= n {
                self.activate(index - 1);
            }
            return;
        }
        if name == "last_tab" {
            if n > 0 { self.activate(n - 1); }
            return;
        }
        match name {
            "newtab" => self.command(&json!({ "cmd": "newtab" }), None),
            "closetab" => {
                if let Some(id) = self.tabs.get(self.active).map(|t| t.id) {
                    self.close_tab(id);
                }
            }
            "focus_url" => {
                let _ = self.ui.focus();
                let _ = self.ui.evaluate_script("focusUrl()");
            }
            "reload" | "back" | "forward" | "bookmark" | "private" | "downloads" => {
                self.command(&json!({ "cmd": name }), None)
            }
            "find" => {
                let _ = self.ui.evaluate_script("showFind()");
            }
            "print" => {
                if let Some(view) = self.tabs.get(self.active).and_then(|t| t.view.as_ref()) {
                    let _ = view.print();
                }
            }
            "devtools" => {
                if let Some(view) = self.tabs.get(self.active).and_then(|t| t.view.as_ref()) {
                    view.open_devtools();
                }
            }
            "zoom_in" | "zoom_out" | "zoom_reset" => {
                self.zoom_factor = match name {
                    "zoom_in" => (self.zoom_factor + 0.1).min(3.0),
                    "zoom_out" => (self.zoom_factor - 0.1).max(0.5),
                    _ => 1.0,
                };
                for tab in &self.tabs {
                    if let Some(view) = &tab.view {
                        let _ = view.zoom(self.zoom_factor);
                    }
                }
            }
            "restore_tab" => {
                if let Some(url) = self.closed_tabs.pop() {
                    self.new_tab(&url, true);
                }
            }
            "next_tab" => {
                if n > 0 {
                    let i = (self.active + 1) % n;
                    self.activate(i);
                }
            }
            "prev_tab" => {
                if n > 0 {
                    let i = (self.active + n - 1) % n;
                    self.activate(i);
                }
            }
            "history" => self.open_page("history"),
            "settings" => self.open_page("settings"),
            _ => {}
        }
    }

    fn on_event(&mut self, e: Ev) {
        match e {
            Ev::Chrome(body) => {
                if let Ok(v) = serde_json::from_str::<Value>(&body) {
                    self.command(&v, None);
                }
            }
            Ev::Page(id, body) => {
                // Solo las páginas internas pueden dar órdenes.
                let internal = self
                    .tabs
                    .iter()
                    .any(|t| t.id == id && t.url.starts_with(INTERNAL));
                if internal {
                    if let Ok(v) = serde_json::from_str::<Value>(&body) {
                        self.command(&v, Some(id));
                    }
                }
            }
            Ev::Hotkey(name) => self.hotkey(&name),
            Ev::Title(id, t) => {
                if let Some(tab) = self.tabs.iter_mut().find(|x| x.id == id) {
                    if !tab.url.starts_with(INTERNAL) {
                        tab.title = t.clone();
                        let url = tab.url.clone();
                        if let Some(h) = self.history.first_mut() {
                            if h.url == url {
                                h.title = t;
                                self.dirty_hist = true;
                            }
                        }
                    }
                }
                self.update_window_title();
                self.push_state();
            }
            Ev::Nav(id, url, fin) => {
                if !(url.starts_with("http://") || url.starts_with("https://")) {
                    return;
                }
                let Some(i) = self.tabs.iter().position(|t| t.id == id) else {
                    return;
                };
                self.tabs[i].url = url;
                self.tabs[i].loading = !fin;
                if fin {
                    self.record_history(i);
                }
                self.dirty_session = true;
                if i == self.active {
                    self.update_window_title();
                }
                self.push_state();
            }
            Ev::NewTab(url) => {
                let t = urlbar::resolve_input(&url, &self.settings.search);
                self.new_tab(&t, true);
            }
            Ev::Toast(m) => self.show_toast(&m),
            Ev::DownloadStarted(id, url, path) => {
                self.downloads.push(DownloadItem {
                    id, url, path, status: "Descargando".to_string(),
                    bytes: 0, total: None, speed: 0, started: Instant::now(),
                });
                self.downloads.truncate(30);
                self.refresh_downloads_page();
                self.show_toast("Descarga iniciada");
            }
            Ev::DownloadProgress(id, bytes, total, speed) => {
                if let Some(item) = self.downloads.iter_mut().find(|d| d.id == id) {
                    item.bytes = bytes; item.total = total; item.speed = speed;
                }
                self.push_state();
                self.update_downloads_page();
            }
            Ev::DownloadFinished(id, _url, path, ok, cancelled) => {
                let mut message = None;
                if let Some(item) = self.downloads.iter_mut().find(|d| d.id == id) {
                    item.path = path;
                    item.status = if cancelled { "Cancelada" } else if ok { "Completada" } else { "Fallida" }.to_string();
                    item.speed = 0;
                    if ok { item.bytes = std::fs::metadata(&item.path).map(|m| m.len()).unwrap_or(item.bytes); }
                    let name = item.path.file_name().unwrap_or_default().to_string_lossy().to_string();
                    message = Some(if cancelled { format!("Descarga cancelada: {name}") } else if ok { format!("Descarga completa: {name}") } else { format!("No se pudo descargar: {name}") });
                }
                self.refresh_downloads_page();
                if let Some(message) = message { self.show_toast(&message); } else { self.push_state(); }
            }
        }
    }

    /// Tareas periódicas (cada segundo): avisos, sincronizar la dirección, dormir pestañas y guardar.
    fn tick(&mut self) {
        if let Some(u) = self.toast_until {
            if Instant::now() >= u {
                self.toast.clear();
                self.toast_until = None;
                self.push_state();
            }
        }

        // Dirección de la pestaña activa (por si la web cambió de página sin recargar).
        let mut new_url: Option<String> = None;
        if let Some(t) = self.tabs.get(self.active) {
            if !t.url.starts_with(INTERNAL) {
                if let Some(v) = &t.view {
                    if let Ok(u) = v.url() {
                        if u != t.url && (u.starts_with("http://") || u.starts_with("https://")) {
                            new_url = Some(u);
                        }
                    }
                }
            }
        }
        if let Some(u) = new_url {
            let a = self.active;
            self.tabs[a].url = u;
            self.dirty_session = true;
            self.push_state();
        }

        // Dormir pestañas que llevan mucho sin usarse: se libera su memoria.
        let minutes = self.settings.sleep_minutes;
        if minutes > 0 {
            let limit = Duration::from_secs(minutes as u64 * 60);
            let active = self.active;
            let mut changed = false;
            for (i, t) in self.tabs.iter_mut().enumerate() {
                if i != active && t.view.is_some() && !t.loading && t.last_active.elapsed() > limit {
                    t.view = None;
                    changed = true;
                }
            }
            if changed {
                self.push_state();
            }
        }

        if self.dirty_hist && !self.private {
            store::save("history.json", &self.history);
            self.dirty_hist = false;
        }
        if self.dirty_session && !self.private {
            self.save_session();
            self.dirty_session = false;
        }
    }

    fn update_downloads_page(&self) {
        let downloads: Vec<Value> = self.downloads.iter().rev().map(|d| json!({
            "id": d.id,
            "url": d.url,
            "path": d.path.to_string_lossy(),
            "name": d.path.file_name().unwrap_or_default().to_string_lossy(),
            "status": d.status,
            "bytes": d.bytes,
            "total": d.total,
            "speed": d.speed,
            "elapsed": d.started.elapsed().as_secs(),
        })).collect();
        let payload = serde_json::to_string(&downloads).unwrap_or_else(|_| "[]".to_string());
        for tab in self.tabs.iter().filter(|t| t.url == format!("{INTERNAL}downloads")) {
            if let Some(view) = &tab.view {
                let _ = view.evaluate_script(&format!(
                    "window.__updateDownloads && window.__updateDownloads({payload});"
                ));
            }
        }
    }

    fn refresh_downloads_page(&mut self) {
        let ids: Vec<u64> = self.tabs.iter()
            .filter(|t| t.url == format!("{INTERNAL}downloads"))
            .map(|t| t.id)
            .collect();
        for id in ids {
            if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
                tab.view = None;
            }
        }
        if self.tabs.get(self.active).map(|t| t.url.as_str()) == Some("utortment://downloads") {
            let active = self.active;
            self.activate(active);
        }
    }

    fn save_session(&self) {
        let s = Session {
            tabs: self.tabs.iter().map(|t| t.url.clone()).collect(),
            active: self.active,
        };
        store::save("session.json", &s);
    }

    fn save_all(&mut self) {
        if self.private {
            return;
        }
        store::save("history.json", &self.history);
        self.save_session();
        store::save("bookmarks.json", &self.bookmarks);
        store::save("settings.json", &self.settings);
    }
}

fn main() {
    let private = std::env::args().any(|a| a == "--private");
    let event_loop = EventLoopBuilder::<Ev>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let icon = Icon::from_rgba(iconart::render(64), 64, 64).ok();
    let window = WindowBuilder::new()
        .with_title(if private { "Utortment (privado)" } else { "Utortment" })
        .with_inner_size(LogicalSize::new(1200.0, 800.0))
        .with_min_inner_size(LogicalSize::new(640.0, 420.0))
        .with_window_icon(icon)
        .build(&event_loop)
        .expect("No se pudo crear la ventana");

    let mut browser = Browser::new(window, proxy, private);

    event_loop.run(move |event, _target, control_flow| {
        // Despierta al menos una vez por segundo para las tareas periódicas; el resto del tiempo duerme.
        *control_flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(1000));
        match event {
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => browser.tick(),
            Event::UserEvent(e) => browser.on_event(e),
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => {
                    browser.save_all();
                    *control_flow = ControlFlow::Exit;
                }
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => browser.relayout(),
                _ => {}
            },
            _ => {}
        }
    });
}
