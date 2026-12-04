# Utortment

<a href="https://utortment.vercel.app/">Webcitie</a>

<a href="https://github.com/MR-Rodolfo/utortment/releases/tag/Utortment010">Releases</a>


Navegador web de escritorio para Windows, escrito en **Rust**: ligero, personalizable y con pestañas que se pueden mover.

> **Importante, para no llevarse sorpresas:** Utortment no trae un motor web propio hecho desde cero (eso lo hacen equipos enormes durante años). La ventana, las pestañas, la barra, los marcadores, el historial y los ajustes son de Rust, y las páginas las dibuja **WebView2**, el motor de Edge que ya viene en Windows 10/11. Por eso los sitios funcionan igual que en un navegador moderno (YouTube, Google, redes sociales...), sin descargar un motor aparte y sin instalar otro navegador.

## Características

- **Pestañas** que se pueden **arrastrar para reordenar**, cerrar con clic central o con la ×.
- **Pestañas dormidas:** las que llevas un rato sin usar liberan su memoria (ajustable o desactivable). Al reabrir el navegador, solo carga la pestaña activa; las demás esperan dormidas.
- **Barra de direcciones inteligente:** escribe una web o una búsqueda. Buscadores: DuckDuckGo (por defecto), Google, Bing y Brave.
- **Marcadores** (estrella), barra de marcadores opcional y página para administrarlos.
- **Historial** con buscador.
- **Ventana privada** (Ctrl+Shift+N): no guarda historial, cookies ni sesión.
- **A tu gusto:** tema oscuro/claro, color de acento, página de inicio, buscador, barra de marcadores, tiempo de pestañas dormidas. Todo se cambia desde Ajustes (Ctrl+,) y se aplica al instante.
- **Se acuerda de todo:** reabre las pestañas de la última vez.
- **Descargas:** se guardan en la carpeta Descargas de Windows; el botón de descarga y Ctrl+J abren el administrador para buscar archivos, abrirlos o mostrar su ubicación. Evita sobrescribir archivos con el mismo nombre. El estado (descargando/completada/fallida) se muestra durante la sesión; no hay porcentaje de progreso ni historial persistente todavía.
- **Zoom:** Ctrl + / Ctrl - / Ctrl 0.
- **Buscar en la página:** Ctrl+F.
- **Imprimir:** Ctrl+P.
- **Herramientas de desarrollo:** F12.
- Ligero: sin Electron ni Chromium propio; usa el WebView2 instalado en el sistema.

## Atajos

| Atajo | Acción |
|---|---|
| Ctrl+T / Ctrl+W | Nueva pestaña / cerrar pestaña |
| Ctrl+Tab / Ctrl+Shift+Tab, Ctrl+AvPág / Ctrl+RePág | Pestaña siguiente / anterior |\n| Ctrl+1…8 / Ctrl+9 | Ir a la pestaña 1–8 / última |
| Ctrl+L / Ctrl+K o Alt+D | Ir a la barra de direcciones |
| F5 o Ctrl+R | Recargar (o detener si está cargando) |
| Alt+Izquierda / Alt+Derecha | Atrás / adelante |
| Ctrl+D | Guardar o quitar marcador |
| Ctrl+H | Historial |
| Ctrl+J | Administrador de descargas |
| Ctrl+F | Buscar en la página |
| Ctrl+P | Imprimir |
| F12 | Herramientas de desarrollo |
| Ctrl + / Ctrl - / Ctrl 0 | Aumentar / reducir / restablecer zoom |
| Ctrl+Shift+T | Reabrir la última pestaña cerrada |
| Ctrl+, | Ajustes |
| Ctrl+Shift+N | Ventana privada |

## Compilar (Windows)

**Requisitos (una sola vez):**
1. [Rust](https://rustup.rs) (opción 1 por defecto).
2. [MSYS2](https://www.msys2.org). Luego, en la terminal *MSYS2 MINGW64*: `pacman -S mingw-w64-x86_64-gcc`.
3. WebView2 Runtime: ya viene en Windows 11 y en casi todos los Windows 10 con Edge. Si no, [descárgalo aquí](https://developer.microsoft.com/microsoft-edge/webview2/).

**Compilar:** en PowerShell, dentro de la carpeta del proyecto:

```powershell
powershell -ExecutionPolicy Bypass -File .\compilador\compilar.ps1
```

Al terminar queda todo listo en `dist\Utortment\`:

```
utortment.exe
WebView2Loader.dll
```

> Con el toolchain GNU el programa **necesita `WebView2Loader.dll` junto al `.exe`**; el script la copia solo. Si mueves el programa a otro lugar, lleva los dos archivos.

## Dónde guarda tus datos

`%APPDATA%\Utortment\` (ajustes, marcadores, historial y sesión en JSON; la carpeta `profile` es del motor web: cookies, caché, etc.).

## Estructura

```
src/main.rs      Ventana, pestañas, comandos y eventos
src/pages.rs     Barra superior y páginas internas (HTML/CSS/JS)
src/store.rs     Ajustes, marcadores, historial y sesión en disco
src/urlbar.rs    Interpretar lo que se escribe en la barra
src/iconart.rs   Icono dibujado por código
build.rs         Genera e incrusta el icono del .exe
compilador/      Script para compilar
```

Para cambiar el aspecto, edita el HTML/CSS de `src/pages.rs`: es la barra y las páginas internas, y no hace falta tocar nada de Rust para retocar colores, tamaños o distribución.

## Limitaciones conocidas (v0.1)

- **Sin extensiones** del navegador ni sincronización de cuenta.
- Los **popups** (`window.open`) se abren como pestaña nueva, así que algunos inicios de sesión con ventana emergente (por ejemplo «Iniciar sesión con Google» en ciertos sitios) pueden no funcionar.
- El **pantalla completa** de un video usa solo el área de la página, no toda la pantalla.
- Una **pestaña dormida** se recarga al abrirla; si estaba reproduciendo música en segundo plano, se detiene. Se puede desactivar en Ajustes (0 minutos = nunca).
- Los botones atrás/adelante están siempre activos (el motor no avisa cuándo hay historial).
- Los iconos de las pestañas se piden directamente a cada sitio (`/favicon.ico`).
- **Compatibilidad:** esta versión sigue usando WebView2 a través de `wry` 0.56.1; no se ha migrado a CEF/Chromium. Windows 7 no está garantizado y necesitaría un runtime WebView2 antiguo compatible, sin soporte de seguridad actual.
- **Estado del código:** las modificaciones de descargas y atajos aún deben compilarse y probarse en Windows real.

## Autor

**xyvenqorix**
- GitHub: [MR-Rodolfo](https://github.com/MR-Rodolfo)
- Web: <https://xyvenqorix.vercel.app>

Colaboración en el desarrollo: Claude (Anthropic).

## Licencia

[MIT](LICENSE) 
 
