# Utortment

Utortment is a small **native Rust web reader**, not a full modern browser engine. This version removes Wry/WebView2, so it does not require the WebView2 runtime/DLL. Its GUI is built with egui and it fetches pages with Rust + rustls.

## What it can do

- Open HTTP/HTTPS addresses and search DuckDuckGo.
- Back/forward navigation and a list of links extracted from the page.
- Download a listed link with the button beside it; files go to the user's `Downloads` folder. Binary links open as downloads.
- Network requests run on worker threads; pages are limited to 8 MiB and downloads to 1 GiB.

## Important limitations

This intentionally lightweight app displays extracted text, **not the original page layout**. It does not execute JavaScript, render CSS/images/video, support tabs, browser extensions, cookies, or modern web-app behavior. A full-featured browser needs a browser engine (for example Chromium/WebView2/Servo), which is large and cannot realistically be replaced by a short Rust application. Rust does not make the entire program automatically memory-leak-free.

## Build on Windows (MSYS2 MinGW64)

Install Rust via rustup and MSYS2 MinGW64. From the project root run:

```powershell
powershell -ExecutionPolicy Bypass -File .\compilador\compilar.ps1
```

The executable is `target\x86_64-pc-windows-gnu\release\utortment.exe`. This build no longer links Wry or needs the WebView2 runtime. Windows still uses normal system DLLs; a standalone executable with no operating-system DLL dependencies is not possible.
