use eframe::egui;
use reqwest::blocking::{Client, Response};
use scraper::{Html, Selector};
use std::{
    io::{Read, Write},
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::Duration,
};
use url::Url;

const HOME: &str = "https://duckduckgo.com";
const MAX_PAGE_BYTES: u64 = 8 * 1024 * 1024;
const MAX_DOWNLOAD_BYTES: u64 = 1024 * 1024 * 1024;

#[derive(Debug)]
enum Message {
    Page { requested: Url, title: String, text: String, links: Vec<(String, Url)> },
    Downloaded(PathBuf),
    Error(String),
}

struct BrowserApp {
    address: String,
    page_title: String,
    page_text: String,
    links: Vec<(String, Url)>,
    status: String,
    history: Vec<Url>,
    history_index: usize,
    sender: Sender<Message>,
    receiver: Receiver<Message>,
}

impl Default for BrowserApp {
    fn default() -> Self {
        let (sender, receiver) = mpsc::channel();
        let mut app = Self {
            address: HOME.to_owned(),
            page_title: "Utortment".to_owned(),
            page_text: "Rust ligero: lector web de texto con navegación y descargas. No ejecuta JavaScript ni presenta el diseño/CSS de los sitios.".to_owned(),
            links: Vec::new(),
            status: "Listo".to_owned(),
            history: Vec::new(),
            history_index: 0,
            sender,
            receiver,
        };
        if let Ok(url) = parse_address(HOME) { app.navigate(url, true); }
        app
    }
}

impl BrowserApp {
    fn navigate(&mut self, url: Url, add_history: bool) {
        if add_history {
            self.history.truncate(self.history_index);
            self.history.push(url.clone());
            self.history_index = self.history.len();
        }
        self.address = url.to_string();
        self.status = format!("Cargando {}", url);
        let sender = self.sender.clone();
        thread::spawn(move || fetch_page(url, sender));
    }

    fn download(&mut self, url: Url) {
        self.status = format!("Descargando {}", url);
        let sender = self.sender.clone();
        thread::spawn(move || download_url(url, sender));
    }

    fn poll_messages(&mut self) {
        while let Ok(message) = self.receiver.try_recv() {
            match message {
                Message::Page { requested, title, text, links } => {
                    self.address = requested.to_string();
                    self.page_title = if title.trim().is_empty() { requested.host_str().unwrap_or("Página").to_owned() } else { title };
                    self.page_text = text;
                    self.links = links;
                    self.status = format!("Página cargada: {} enlaces", self.links.len());
                }
                Message::Downloaded(path) => self.status = format!("Descarga guardada en: {}", path.display()),
                Message::Error(error) => self.status = format!("Error: {error}"),
            }
        }
    }
}

impl eframe::App for BrowserApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_messages();
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.add_enabled(self.history_index > 1, egui::Button::new("← Atrás")).clicked() {
                    self.history_index -= 1;
                    if let Some(url) = self.history.get(self.history_index - 1).cloned() { self.navigate(url, false); }
                }
                if ui.add_enabled(self.history_index < self.history.len(), egui::Button::new("Adelante →")).clicked() {
                    if let Some(url) = self.history.get(self.history_index).cloned() {
                        self.history_index += 1;
                        self.navigate(url, false);
                    }
                }
                if ui.button("Inicio").clicked() { if let Ok(url) = parse_address(HOME) { self.navigate(url, true); } }
                let address = ui.add_sized([ui.available_width() - 70.0, 28.0], egui::TextEdit::singleline(&mut self.address).hint_text("Escribe una dirección web o búsqueda"));
                if address.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                    if let Ok(url) = parse_address(&self.address) { self.navigate(url, true); }
                    else { self.status = "Dirección no válida; usa HTTP o HTTPS".to_owned(); }
                }
                if ui.button("Ir").clicked() {
                    if let Ok(url) = parse_address(&self.address) { self.navigate(url, true); }
                    else { self.status = "Dirección no válida; usa HTTP o HTTPS".to_owned(); }
                }
            });
        });
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| { ui.label(&self.status); });
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading(&self.page_title);
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add(egui::Label::new(&self.page_text).wrap());
                if !self.links.is_empty() {
                    ui.add_space(16.0);
                    ui.heading("Enlaces de la página");
                    // Do not mutate `self` while its links are immutably borrowed.
                    // Record the user's selection, then apply it after the loop.
                    let mut selected_action: Option<(Url, bool)> = None;
                    for (label, url) in self.links.iter().take(200) {
                        let display_label = if label.trim().is_empty() { url.as_str() } else { label.trim() };
                        ui.horizontal(|ui| {
                            if ui.link(display_label).clicked() { selected_action = Some((url.clone(), false)); }
                            if ui.small_button("Descargar").clicked() { selected_action = Some((url.clone(), true)); }
                        });
                    }
                    if self.links.len() > 200 { ui.label("Se muestran los primeros 200 enlaces."); }
                    if let Some((url, is_download)) = selected_action {
                        if is_download { self.download(url); } else { self.navigate(url, true); }
                    }
                }
            });
        });
        ctx.request_repaint_after(Duration::from_millis(100));
    }
}

fn parse_address(input: &str) -> Result<Url, String> {
    let input = input.trim();
    let candidate = if input.is_empty() { HOME.to_owned() }
    else if input.contains("://") { input.to_owned() }
    else if input.contains('.') && !input.chars().any(char::is_whitespace) { format!("https://{input}") }
    else {
        let mut search = Url::parse("https://duckduckgo.com/").map_err(|e| e.to_string())?;
        search.query_pairs_mut().append_pair("q", input);
        search.to_string()
    };
    let url = Url::parse(&candidate).map_err(|e| e.to_string())?;
    if matches!(url.scheme(), "http" | "https") { Ok(url) } else { Err("Solo se permiten direcciones HTTP y HTTPS".to_owned()) }
}

fn client() -> Result<Client, String> {
    Client::builder().user_agent("Utortment/0.2 (Rust lightweight web reader)")
        .timeout(Duration::from_secs(45)).build().map_err(|e| e.to_string())
}

fn fetch_page(url: Url, sender: Sender<Message>) {
    let result = (|| -> Result<Message, String> {
        let response = client()?.get(url.clone()).send().map_err(|e| e.to_string())?.error_for_status().map_err(|e| e.to_string())?;
        let final_url = response.url().clone();
        let content_type = response.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").to_ascii_lowercase();
        if !content_type.contains("text/html") && !content_type.contains("text/plain") && !content_type.is_empty() {
            return save_response(response, &final_url).map(Message::Downloaded);
        }
        let mut bytes = Vec::new();
        response.take(MAX_PAGE_BYTES + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        if bytes.len() as u64 > MAX_PAGE_BYTES { return Err("La página supera el límite de 8 MiB".to_owned()); }
        let source = String::from_utf8_lossy(&bytes).into_owned();
        let document = Html::parse_document(&source);
        let title_selector = Selector::parse("title").map_err(|e| e.to_string())?;
        let body_selector = Selector::parse("body").map_err(|e| e.to_string())?;
        let link_selector = Selector::parse("a[href]").map_err(|e| e.to_string())?;
        let title = document.select(&title_selector).next().map(|n| n.text().collect::<String>()).unwrap_or_default();
        let text = if content_type.contains("text/plain") { source } else {
            document.select(&body_selector).next().map(|body| body.text().collect::<Vec<_>>().join(" "))
                .unwrap_or_else(|| "No se encontró texto visible en esta página.".to_owned())
                .split_whitespace().collect::<Vec<_>>().join(" ")
        };
        let mut links = Vec::new();
        for node in document.select(&link_selector) {
            if let Some(href) = node.value().attr("href") {
                if let Ok(link) = final_url.join(href) {
                    if matches!(link.scheme(), "http" | "https") && !links.iter().any(|(_, existing): &(String, Url)| existing == &link) {
                        links.push((node.text().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" "), link));
                    }
                }
            }
        }
        Ok(Message::Page { requested: final_url, title, text, links })
    })();
    let _ = sender.send(result.unwrap_or_else(Message::Error));
}

fn download_url(url: Url, sender: Sender<Message>) {
    let result = client().and_then(|client| client.get(url.clone()).send().map_err(|e| e.to_string())?.error_for_status().map_err(|e| e.to_string()))
        .and_then(|response| save_response(response, &url));
    let _ = sender.send(result.map(Message::Downloaded).unwrap_or_else(Message::Error));
}

fn save_response(mut response: Response, url: &Url) -> Result<PathBuf, String> {
    let directory = download_directory();
    std::fs::create_dir_all(&directory).map_err(|e| format!("no se pudo crear {}: {e}", directory.display()))?;
    let name = url.path_segments().and_then(|segments| segments.filter(|s| !s.is_empty()).last()).unwrap_or("descarga");
    let safe_name: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' ) { c } else { '_' }).take(120).collect();
    let safe_name = if safe_name.is_empty() || safe_name == "." || safe_name == ".." { "descarga" } else { &safe_name };
    let mut path = directory.join(safe_name);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("descarga").to_owned();
    let extension = path.extension().and_then(|s| s.to_str()).map(|e| format!(".{e}")).unwrap_or_default();
    let mut suffix = 1;
    while path.exists() { path = directory.join(format!("{stem} ({suffix}){extension}")); suffix += 1; }
    let mut file = std::fs::File::create(&path).map_err(|e| e.to_string())?;
    let written = std::io::copy(&mut response.by_ref().take(MAX_DOWNLOAD_BYTES + 1), &mut file).map_err(|e| e.to_string())?;
    if written > MAX_DOWNLOAD_BYTES {
        drop(file);
        let _ = std::fs::remove_file(&path);
        return Err("La descarga supera el límite de 1 GiB".to_owned());
    }
    file.flush().map_err(|e| e.to_string())?;
    Ok(path)
}

fn download_directory() -> PathBuf {
    std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from).unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
        .join("Downloads")
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1100.0, 760.0]).with_min_inner_size([650.0, 420.0]),
        ..Default::default()
    };
    eframe::run_native("Utortment — navegador Rust ligero", options, Box::new(|_cc| Ok(Box::new(BrowserApp::default()))))
}

#[cfg(test)]
mod tests {
    use super::parse_address;
    #[test]
    fn adds_https_to_a_domain() { assert_eq!(parse_address("example.com").unwrap().as_str(), "https://example.com/"); }
    #[test]
    fn searches_plain_text() { assert_eq!(parse_address("rust web browser").unwrap().as_str(), "https://duckduckgo.com/?q=rust+web+browser"); }
    #[test]
    fn rejects_non_web_schemes() { assert!(parse_address("file:///etc/passwd").is_err()); }
}
