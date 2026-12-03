use std::{env, process};
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    window::WindowBuilder,
};
use url::Url;
use wry::WebViewBuilder;

const HOME: &str = "https://duckduckgo.com";

// Inject a small browser toolbar into every page. Navigation remains inside the
// same WebView, so links and ordinary downloads use the WebView2 runtime.
const BROWSER_UI: &str = r#"
(() => {
  if (window.__utortmentToolbarInstalled) return;
  window.__utortmentToolbarInstalled = true;
  const host = document.createElement('div');
  host.id = 'utortment-toolbar-host';
  host.style.cssText = 'position:fixed;z-index:2147483647;inset:0 0 auto 0;height:52px;background:#111827;box-shadow:0 2px 8px #0006';
  const root = host.attachShadow({mode:'open'});
  root.innerHTML = `
    <style>
      *{box-sizing:border-box} .bar{height:52px;display:flex;align-items:center;gap:7px;padding:7px 10px;font:14px system-ui,sans-serif;color:#f9fafb}
      button{height:36px;min-width:36px;border:0;border-radius:7px;background:#263449;color:inherit;font-size:18px;cursor:pointer}
      button:hover{background:#374a63} form{flex:1;display:flex} input{width:100%;height:36px;border:1px solid #475569;border-radius:8px;background:#f8fafc;color:#111827;padding:0 12px;font:14px system-ui,sans-serif;outline:none}
      input:focus{border-color:#60a5fa;box-shadow:0 0 0 2px #60a5fa55} .brand{font-weight:700;color:#93c5fd;padding:0 5px}
    </style>
    <div class="bar"><span class="brand">Utortment</span>
      <button id="back" title="Atrás" aria-label="Atrás">←</button>
      <button id="forward" title="Adelante" aria-label="Adelante">→</button>
      <button id="reload" title="Recargar" aria-label="Recargar">↻</button>
      <form><input id="address" aria-label="Dirección o búsqueda" autocomplete="url" spellcheck="false"></form>
    </div>`;
  document.documentElement.appendChild(host);
  document.documentElement.style.setProperty('scroll-padding-top','58px');
  const address = root.getElementById('address');
  const updateAddress = () => { address.value = location.href; };
  updateAddress();
  root.getElementById('back').onclick = () => history.back();
  root.getElementById('forward').onclick = () => history.forward();
  root.getElementById('reload').onclick = () => location.reload();
  root.querySelector('form').addEventListener('submit', event => {
    event.preventDefault();
    const text = address.value.trim();
    if (!text) return;
    const target = /^[a-z][a-z0-9+.-]*:\/\//i.test(text)
      ? text
      : (text.includes('.') && !/\s/.test(text) ? 'https://' + text : 'https://duckduckgo.com/?q=' + encodeURIComponent(text));
    try {
      const url = new URL(target);
      if (url.protocol === 'http:' || url.protocol === 'https:') location.href = url.href;
      else address.value = 'Solo se permiten direcciones HTTP y HTTPS';
    } catch (_) { address.value = 'Dirección no válida'; }
  });
  addEventListener('popstate', updateAddress);
  addEventListener('keydown', event => {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'l') {
      event.preventDefault(); address.focus(); address.select();
    }
  });
})();
"#;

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

    let _webview = WebViewBuilder::new(&window)
        .with_url(start_url.as_str())
        .with_initialization_script(BROWSER_UI)
        .build()?;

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
