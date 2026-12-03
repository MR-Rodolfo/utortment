# Utortment

Utortment is an early Rust desktop-browser shell. It uses **Wry** to embed the operating system's WebView2 engine on Windows; it does not yet include a browser engine written in Rust. This is a starting point, not yet a complete browser: there is currently one web view, no address bar or tab UI, and no extension system.

## Build on Windows (MSYS2 MinGW64)

1. Install Rust with rustup and MSYS2 MinGW64. Install the `mingw-w64-x86_64-gcc` package and ensure `C:\msys64\mingw64\bin` is available.
2. Install the Microsoft Edge WebView2 Runtime if it is not already present.
3. From the project root, run:

   ```powershell
   powershell -ExecutionPolicy Bypass -File .\compilador\compilar.ps1
   ```

The executable is written to `target\x86_64-pc-windows-gnu\release\utortment.exe`.

## Run / search

```powershell
cargo run -- https://www.rust-lang.org
cargo run -- "rust webview"
```

A domain is opened with HTTPS; plain text is searched using DuckDuckGo. Only HTTP and HTTPS URLs are accepted.

## Roadmap

A complete browser needs considerably more than a window around a web view: navigation controls and tabs, persistent bookmarks/history, downloads, privacy controls, and a carefully sandboxed extension API. The embedded web engine is supplied by the platform and has its own memory and security characteristics; Rust alone does not guarantee that the complete application is leak-free or secure. These features should be designed and tested incrementally rather than represented as already implemented.
