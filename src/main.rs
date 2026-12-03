use std::{env, process};
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    window::WindowBuilder,
};
use url::Url;
use wry::WebViewBuilder;

const HOME: &str = "https://duckduckgo.com";

fn browser_url(input: Option<String>) -> Url {
    let raw = input.unwrap_or_else(|| HOME.to_owned());
    let candidate = if raw.contains("://") {
        raw
    } else if raw.contains('.') && !raw.contains(char::is_whitespace) {
        format!("https://{raw}")
    } else {
        format!("https://duckduckgo.com/?q={}", raw.replace(' ', "+"))
    };

    match Url::parse(&candidate) {
        Ok(url) if matches!(url.scheme(), "http" | "https") => url,
        _ => {
            eprintln!("URL no válida. Solo se permiten páginas HTTP y HTTPS.");
            process::exit(2);
        }
    }
}

fn main() -> wry::Result<()> {
    let start_url = browser_url(env::args().nth(1));
    let event_loop = EventLoop::new();
    let window = WindowBuilder::new()
        .with_title("Utortment — navegador Rust")
        .with_inner_size(tao::dpi::LogicalSize::new(1200.0, 800.0))
        .build(&event_loop)
        .expect("No se pudo crear la ventana");

    let _webview = WebViewBuilder::new()
        .with_url(start_url.as_str())
        .build(&window)?;

    println!("Utortment está abierto en {start_url}");
    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        if let Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } = event
        {
            *control_flow = ControlFlow::Exit;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::browser_url;

    #[test]
    fn adds_https_to_a_domain() {
        assert_eq!(browser_url(Some("example.com".into())).as_str(), "https://example.com/");
    }

    #[test]
    fn turns_search_terms_into_a_search() {
        assert_eq!(
            browser_url(Some("rust browser".into())).as_str(),
            "https://duckduckgo.com/?q=rust+browser"
        );
    }
}
