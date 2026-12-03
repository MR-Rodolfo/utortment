# Utortment

Utortment is an early Rust desktop-browser shell using **Wry** and the operating system's WebView2 engine on Windows. The current version has a navigation/search bar, back/forward/reload buttons, and HTTP/HTTPS browsing. It is not a browser engine written in Rust; Wry embeds WebView2.

## Build on Windows (MSYS2 MinGW64)

1. Install Rust with rustup and MSYS2 MinGW64. Install `mingw-w64-x86_64-gcc` and ensure `C:\msys64\mingw64\bin` is available.
2. Install the Microsoft Edge WebView2 Runtime if it is not already present.
3. From the project root, run:

   ```powershell
   powershell -ExecutionPolicy Bypass -File .\compilador\compilar.ps1
   ```

The executable is written to `target\x86_64-pc-windows-gnu\release\utortment.exe`.

## Use

```powershell
cargo run -- https://www.rust-lang.org
cargo run -- "rust webview"
```

Enter a URL or search terms in the toolbar. Standard web links and downloads are handled by the embedded WebView2 runtime; downloaded files use its default download behavior/location. This version does not yet include a custom download list/manager, tabs, bookmarks, or extensions.

## Security and scope

Only HTTP and HTTPS are accepted by the address bar. This is a lightweight starting point, not yet a complete browser: the web engine and its memory behavior are supplied by the operating system, so using Rust does not guarantee that the whole application is leak-free or secure. Extension support is intentionally not included in this initial scope.
