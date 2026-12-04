//! Páginas del navegador hechas en HTML: la barra superior (pestañas y herramientas)
//! y las páginas internas (nueva pestaña, ajustes, marcadores, historial y descargas).
//! Todo texto dinámico se pone con textContent (nunca como HTML) para evitar inyecciones.

use crate::store::{valid_hex, Bookmark, HistoryItem, Settings};
use crate::urlbar::ENGINES;
use serde_json::{json, Value};

/// Colores del tema (variables CSS).
pub fn vars_css(theme: &str, accent: &str) -> String {
    let accent = if valid_hex(accent) { accent } else { "#7c6cff" };
    let (bg, panel, panel2, text, muted, border) = if theme == "light" {
        ("#f4f5f9", "#ffffff", "#eceef5", "#1b1e28", "#6b7188", "#d9dce8")
    } else {
        ("#14161d", "#1b1e28", "#252a3b", "#e8eaf2", "#8b91a7", "#2e3345")
    };
    format!(
        ":root{{--bg:{bg};--panel:{panel};--panel2:{panel2};--text:{text};--muted:{muted};--border:{border};--accent:{accent}}}"
    )
}

/// Color de fondo del motor web antes de que cargue la página (evita el parpadeo blanco).
pub fn bg_rgba(theme: &str) -> (u8, u8, u8, u8) {
    if theme == "light" {
        (244, 245, 249, 255)
    } else {
        (20, 22, 29, 255)
    }
}

pub fn internal_title(name: &str) -> &'static str {
    match name {
        "newtab" => "Nueva pestaña",
        "settings" => "Ajustes",
        "bookmarks" => "Marcadores",
        "history" => "Historial",
        "downloads" => "Descargas",
        _ => "Utortment",
    }
}

// ----------------------------------------------------------------------------
// Atajos de teclado (se inyectan en la barra y en cada página web)
// ----------------------------------------------------------------------------

const HOTKEYS: &str = r##"(function(){var P=__POST__;addEventListener('keydown',function(e){var c=e.ctrlKey||e.metaKey,k=(e.key||'').toLowerCase(),n=null;
if(c&&!e.shiftKey&&k==='t')n='newtab';
else if(c&&k==='w')n='closetab';
else if((c&&(k==='l'||k==='k'))||(e.altKey&&k==='d'))n='focus_url';
else if(k==='f5'||(c&&k==='r'))n='reload';
else if(e.altKey&&k==='arrowleft')n='back';
else if(e.altKey&&k==='arrowright')n='forward';
else if(c&&k==='tab')n=e.shiftKey?'prev_tab':'next_tab';
else if(c&&k==='pageup')n='prev_tab';
else if(c&&k==='pagedown')n='next_tab';
else if(c&&/^[1-8]$/.test(k))n='tab_'+k;
else if(c&&k==='9')n='last_tab';
else if(c&&!e.shiftKey&&k==='d')n='bookmark';
else if(c&&!e.shiftKey&&k==='h')n='history';
else if(c&&!e.shiftKey&&k==='j')n='downloads';
else if(c&&!e.shiftKey&&k==='f')n='find';
else if(c&&!e.shiftKey&&k==='p')n='print';
else if(e.key==='F12')n='devtools';
else if(c&&e.shiftKey&&k==='n')n='private';
else if(c&&e.shiftKey&&k==='t')n='restore_tab';
else if(c&&k===',')n='settings';
else if(c&&(k==='+'||k==='='||e.key==='Add'))n='zoom_in';
else if(c&&(k==='-'||e.key==='Subtract'))n='zoom_out';
else if(c&&k==='0')n='zoom_reset';
if(n){e.preventDefault();e.stopPropagation();P(n);}},true);})();"##;

/// Para las páginas web: solo envía el nombre del atajo (las webs no pueden mandar otra cosa).
pub fn hotkeys_web() -> String {
    HOTKEYS.replace(
        "__POST__",
        "function(n){if(window.ipc)window.ipc.postMessage('hk:'+n)}",
    )
}

// ----------------------------------------------------------------------------
// Barra superior: pestañas, navegación, dirección y marcadores
// ----------------------------------------------------------------------------

const CHROME: &str = r##"<!doctype html><html><head><meta charset='utf-8'><style id='vars'>__VARS__</style><style>
*{box-sizing:border-box;margin:0;padding:0}
html,body{height:100%;overflow:hidden;background:var(--bg);color:var(--text);font:13px 'Segoe UI',system-ui,sans-serif;user-select:none}
body.priv{--bg:#241a33;--panel:#2d2140}
#tabs{display:flex;align-items:flex-end;height:38px;padding:6px 8px 0;gap:4px}
.tab{display:flex;align-items:center;gap:8px;min-width:48px;max-width:220px;flex:0 1 200px;height:32px;padding:0 6px 0 10px;border-radius:9px 9px 0 0;color:var(--muted);cursor:default}
.tab:hover{background:var(--panel2)}
.tab.active{background:var(--panel);color:var(--text)}
.tab.dragover{box-shadow:inset 3px 0 0 var(--accent)}
.fav{width:16px;height:16px;border-radius:4px;display:grid;place-items:center;font-size:10px;font-weight:700;color:#fff;background:var(--accent);flex:none;overflow:hidden}
.fav img{width:16px;height:16px;background:var(--bg)}
.fav.load{animation:pulse 1s infinite}
@keyframes pulse{50%{opacity:.35}}
.t{flex:1;min-width:0;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.tab.sleeping .t{opacity:.55;font-style:italic}
.x{width:18px;height:18px;border-radius:50%;display:grid;place-items:center;flex:none;opacity:0;font-size:14px}
.tab:hover .x,.tab.active .x{opacity:.8}
.x:hover{background:var(--border)}
#new{width:28px;height:28px;margin-bottom:2px;border-radius:8px;display:grid;place-items:center;color:var(--muted);cursor:pointer;flex:none;font-size:18px}
#new:hover{background:var(--panel2);color:var(--text)}
#bar{position:relative;display:flex;align-items:center;gap:4px;height:42px;padding:0 8px;background:var(--panel)}
.btn{width:32px;height:32px;border-radius:8px;display:grid;place-items:center;cursor:pointer;flex:none}
.btn:hover{background:var(--panel2)}
.btn svg{width:18px;height:18px;stroke:currentColor;fill:none;stroke-width:2;stroke-linecap:round;stroke-linejoin:round}
.btn.on svg{fill:var(--accent);stroke:var(--accent)}
.is{display:none}
.stop .ir{display:none}
.stop .is{display:block}
#url{flex:1;height:32px;border-radius:16px;border:1px solid var(--border);background:var(--bg);color:var(--text);padding:0 14px;font:13px 'Segoe UI',system-ui,sans-serif;outline:none;user-select:text;margin:0 4px}
#url:focus{border-color:var(--accent)}
#prog{position:absolute;left:0;bottom:0;height:2px;width:0;background:var(--accent);transition:width .4s}
#dl-indicator{display:none;align-items:center;gap:6px;height:28px;padding:0 9px;border:1px solid var(--border);border-radius:14px;color:var(--accent);font-size:11px;font-weight:600;white-space:nowrap;cursor:pointer;flex:none}
#dl-indicator:hover{background:var(--panel2)}
#bm{display:flex;gap:6px;height:30px;align-items:center;padding:0 8px;background:var(--panel);overflow:hidden;border-top:1px solid var(--border)}
.chip{padding:3px 10px;border-radius:12px;background:var(--panel2);cursor:pointer;white-space:nowrap;max-width:170px;overflow:hidden;text-overflow:ellipsis}
.chip:hover{background:var(--border)}
#toast{position:absolute;right:12px;top:4px;padding:5px 12px;border-radius:8px;background:var(--accent);color:#fff;display:none;font-size:12px;z-index:5}
</style></head><body>
<div id='toast'></div>
<div id='tabs'><div id='new' title='Nueva pestaña (Ctrl+T)'>+</div></div>
<div id='bar'>
<div class='btn' id='b-back' title='Atrás (Alt+Izquierda)'><svg viewBox='0 0 24 24'><path d='M15 18l-6-6 6-6'/></svg></div>
<div class='btn' id='b-fwd' title='Adelante (Alt+Derecha)'><svg viewBox='0 0 24 24'><path d='M9 18l6-6-6-6'/></svg></div>
<div class='btn' id='b-reload' title='Recargar (F5)'><svg class='ir' viewBox='0 0 24 24'><path d='M21 12a9 9 0 1 1-3-6.7'/><path d='M21 4v5h-5'/></svg><svg class='is' viewBox='0 0 24 24'><path d='M18 6L6 18M6 6l12 12'/></svg></div>
<div class='btn' id='b-home' title='Inicio'><svg viewBox='0 0 24 24'><path d='M3 11l9-8 9 8'/><path d='M5 10v10h14V10'/></svg></div>
<input id='url' spellcheck='false' autocomplete='off' placeholder='Busca o escribe una dirección'>
<div class='btn' id='b-star' title='Guardar marcador (Ctrl+D)'><svg viewBox='0 0 24 24'><polygon points='12 2 15 9 22 9.5 17 14.5 18.5 22 12 18 5.5 22 7 14.5 2 9.5 9 9'/></svg></div>
<div class='btn' id='b-bm' title='Marcadores'><svg viewBox='0 0 24 24'><path d='M6 4h12v17l-6-4-6 4z'/></svg></div>
<div class='btn' id='b-hist' title='Historial (Ctrl+H)'><svg viewBox='0 0 24 24'><circle cx='12' cy='12' r='9'/><path d='M12 7v5l3 2'/></svg></div>
<div class='btn' id='b-dl' title='Descargas (Ctrl+J)'><svg viewBox='0 0 24 24'><path d='M12 3v12m-5-5 5 5 5-5M4 19v2h16v-2'/></svg></div>
<div id='dl-indicator' title='Ver descargas'></div>
<div class='btn' id='b-priv' title='Ventana privada (Ctrl+Shift+N)'><svg viewBox='0 0 24 24'><circle cx='7' cy='14' r='3.5'/><circle cx='17' cy='14' r='3.5'/><path d='M10.5 14h3M3 14l2-8h4M21 14l-2-8h-4'/></svg></div>
<div class='btn' id='b-set' title='Ajustes (Ctrl+,)'><svg viewBox='0 0 24 24'><path d='M4 6h10M18 6h2M4 12h4M12 12h8M4 18h12M20 18h0'/><circle cx='16' cy='6' r='2'/><circle cx='10' cy='12' r='2'/><circle cx='18' cy='18' r='2'/></svg></div>
<div id='prog'></div>
</div>
<div id='bm'></div>
<script>
var post=function(o){window.ipc.postMessage(JSON.stringify(o))};
var $=function(i){return document.getElementById(i)};
var drag=null,pending=null,curUrl='';
function applyVars(c){$('vars').textContent=c}
function hostOf(u){try{if(/^https?:/.test(u))return new URL(u).hostname}catch(e){}return ''}
function focusUrl(){var u=$('url');u.focus();u.select()}
function pretty(u){return (u&&u.indexOf('utortment://')===0)?'':(u||'')}
function showFind(){var q=prompt('Buscar en esta página');if(q!==null&&q!=='')post({cmd:'find',text:q})}
function hit(x){var ns=document.querySelectorAll('.tab');for(var i=0;i<ns.length;i++){var r=ns[i].getBoundingClientRect();if(x>=r.left&&x<=r.right)return ns[i]}return null}
function clearDrag(){var all=document.querySelectorAll('.tab');for(var j=0;j<all.length;j++)all[j].classList.remove('dragover')}
function render(s){
 document.body.classList.toggle('priv',!!s.private);
 var old=document.querySelectorAll('.tab');for(var i=0;i<old.length;i++)old[i].remove();
 var nb=$('new');
 s.tabs.forEach(function(t){
  var d=document.createElement('div');
  d.className='tab'+(t.id===s.active?' active':'')+(t.sleeping?' sleeping':'');
  d.title=t.title||t.url;
  var f=document.createElement('div');f.className='fav'+(t.loading?' load':'');
  var h=hostOf(t.url);
  if(h){var im=new Image();im.onerror=function(){im.remove();f.textContent=h.charAt(0).toUpperCase()};im.src='https://'+h+'/favicon.ico';f.appendChild(im)}else{f.textContent='*'}
  var tt=document.createElement('div');tt.className='t';
  tt.textContent=t.title||hostOf(t.url)||(t.url&&t.url.indexOf('utortment://')===0?'Utortment':'Nueva pestaña');
  var x=document.createElement('div');x.className='x';x.textContent='×';
  x.onpointerdown=function(e){e.stopPropagation()};
  x.onclick=function(e){e.stopPropagation();post({cmd:'close',id:t.id})};
  d.onauxclick=function(e){if(e.button===1)post({cmd:'close',id:t.id})};
  d.onpointerdown=function(e){if(e.button!==0)return;drag={id:t.id,x:e.clientX,moved:false};d.setPointerCapture(e.pointerId)};
  d.onpointermove=function(e){if(!drag||drag.id!==t.id)return;if(Math.abs(e.clientX-drag.x)>6){drag.moved=true;d.style.opacity='.6';clearDrag();var o=hit(e.clientX);if(o&&o!==d)o.classList.add('dragover')}};
  d.onpointerup=function(e){if(!drag||drag.id!==t.id)return;var was=drag;drag=null;d.style.opacity='';clearDrag();if(was.moved){var o=hit(e.clientX);if(o&&o!==d){var list=Array.prototype.slice.call(document.querySelectorAll('.tab'));post({cmd:'move',id:t.id,to:list.indexOf(o)})}}else{post({cmd:'switch',id:t.id})}if(pending){var p=pending;pending=null;render(p)}};
  d.append(f,tt,x);
  $('tabs').insertBefore(d,nb);
 });
 var u=$('url');
 var act=null;for(var k=0;k<s.tabs.length;k++)if(s.tabs[k].id===s.active)act=s.tabs[k];
 curUrl=act?act.url:'';
 if(document.activeElement!==u)u.value=pretty(curUrl);
 $('b-star').classList.toggle('on',!!s.bookmarked);
 $('b-reload').classList.toggle('stop',!!(act&&act.loading));
 $('prog').style.width=(act&&act.loading)?'70%':'0';
 var bm=$('bm');bm.style.display=s.show_bar?'flex':'none';bm.textContent='';
 (s.bar||[]).forEach(function(b){var c=document.createElement('div');c.className='chip';c.textContent=b.title||b.url;c.title=b.url;c.onclick=function(){post({cmd:'go',text:b.url})};bm.appendChild(c)});
 var activeDownloads=(s.downloads||[]).filter(function(d){return d.status==='Descargando'});
 var di=$('dl-indicator');di.style.display=(s.show_download_indicator&&activeDownloads.length)?'flex':'none';
 if(activeDownloads.length){var total=0,known=0;activeDownloads.forEach(function(d){if(d.total&&d.total>0){total+=d.total;known+=d.bytes||0}});di.textContent='↓ '+activeDownloads.length+(activeDownloads.length===1&&total>0?' · '+Math.min(100,Math.floor(known*100/total))+'%':'');di.title=activeDownloads.length+' descarga(s) en curso · Abrir descargas'}
 var tz=$('toast');if(s.toast){tz.textContent=s.toast;tz.style.display='block'}else{tz.style.display='none'}
}
function bind(id,cmd,extra){$(id).onclick=function(){var o={cmd:cmd};if(extra)for(var k in extra)o[k]=extra[k];post(o)}}
bind('b-back','back');bind('b-fwd','forward');bind('b-reload','reload');bind('b-home','home');bind('b-star','bookmark');
bind('b-bm','page',{name:'bookmarks'});bind('b-hist','page',{name:'history'});bind('b-dl','page',{name:'downloads'});bind('b-set','page',{name:'settings'});bind('b-priv','private');bind('new','newtab');
$('dl-indicator').onclick=function(){post({cmd:'page',name:'downloads'})};
var U=$('url');
U.addEventListener('keydown',function(e){if(e.key==='Enter'){post({cmd:'go',text:U.value});U.blur()}else if(e.key==='Escape'){U.value=pretty(curUrl);U.blur()}});
U.addEventListener('focus',function(){U.select()});
window.__state=function(s){if(drag){pending=s;return}render(s)};
__HOTKEYS__
post({cmd:'ready'});
</script></body></html>"##;

pub fn chrome_html(theme: &str, accent: &str) -> String {
    let hk = HOTKEYS.replace(
        "__POST__",
        "function(n){window.ipc.postMessage(JSON.stringify({cmd:'hotkey',name:n}))}",
    );
    CHROME
        .replace("__VARS__", &vars_css(theme, accent))
        .replace("__HOTKEYS__", &hk)
}

// ----------------------------------------------------------------------------
// Páginas internas
// ----------------------------------------------------------------------------

const PAGE: &str = r##"<!doctype html><html><head><meta charset='utf-8'><title>__TITLE__</title>
<style id='vars'>__VARS__</style>
<style>
*{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--text);font:14px 'Segoe UI',system-ui,sans-serif}
.wrap{max-width:780px;margin:0 auto;padding:36px 20px}
.center{text-align:center;padding-top:12vh}
h1{font-size:22px;margin:0 0 18px}
.logo{font-size:46px;font-weight:700;letter-spacing:1px;color:var(--accent);margin-bottom:24px}
input,select{background:var(--panel);color:var(--text);border:1px solid var(--border);border-radius:8px;padding:8px 10px;font:inherit;outline:none}
input:focus,select:focus{border-color:var(--accent)}
#q{width:100%;max-width:580px;height:46px;border-radius:23px;padding:0 20px;font-size:16px}
.tiles{display:flex;flex-wrap:wrap;gap:14px;justify-content:center;margin-top:36px}
.tile{width:96px;cursor:pointer;text-align:center}
.ti{width:56px;height:56px;margin:0 auto 8px;border-radius:16px;background:var(--panel2);display:grid;place-items:center;font-size:22px;font-weight:700;color:var(--accent)}
.tile:hover .ti{background:var(--accent);color:#fff}
.tn{font-size:12px;color:var(--muted);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.row{display:flex;align-items:center;justify-content:space-between;gap:16px;padding:14px 0;border-bottom:1px solid var(--border)}
.lbl{font-weight:600}
.hint{font-weight:400;color:var(--muted);font-size:12px;margin-top:2px}
.btn2{background:var(--panel2);color:var(--text);border:1px solid var(--border);border-radius:8px;padding:8px 14px;cursor:pointer;font:inherit}
.btn2:hover{border-color:var(--accent)}
.btn2.red{color:#ff6b6b}
.list .item{display:flex;align-items:center;gap:12px;padding:10px 8px;border-bottom:1px solid var(--border);cursor:pointer}
.list .item:hover{background:var(--panel)}
.item .t{flex:1;min-width:0}
.item .tt{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.item .uu{color:var(--muted);font-size:12px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.item .d{color:var(--muted);font-size:12px;white-space:nowrap}
.x2{width:26px;height:26px;border-radius:50%;display:grid;place-items:center;color:var(--muted);flex:none}
.x2:hover{background:var(--border);color:var(--text)}
#s{width:100%;margin-bottom:12px}
.top{display:flex;justify-content:space-between;align-items:center}
a.l{color:var(--accent);cursor:pointer}
</style></head><body>__BODY__
<script>
var post=function(o){window.ipc.postMessage(JSON.stringify(o))};
function applyVars(c){document.getElementById('vars').textContent=c}
var INIT=__INIT__;var DATA=INIT.data;var SET=INIT.set;var VER=INIT.ver;
__SCRIPT__
</script></body></html>"##;

const NEWTAB_BODY: &str = r##"<div class='wrap center'><div class='logo'>Utortment</div><form id='f'><input id='q' placeholder='Busca o escribe una dirección'></form><div id='tiles' class='tiles'></div></div>"##;

const NEWTAB_JS: &str = r##"document.getElementById('q').focus();
document.getElementById('f').onsubmit=function(e){e.preventDefault();post({cmd:'go',text:document.getElementById('q').value})};
var T=document.getElementById('tiles');
(DATA.bookmarks||[]).slice(0,10).forEach(function(b){var d=document.createElement('div');d.className='tile';var i=document.createElement('div');i.className='ti';i.textContent=((b.title||b.url||'?').trim().charAt(0)||'?').toUpperCase();var n=document.createElement('div');n.className='tn';n.textContent=b.title||b.url;d.append(i,n);d.onclick=function(){post({cmd:'go',text:b.url})};T.appendChild(d)});"##;

const SETTINGS_BODY: &str = r##"<div class='wrap'><h1>Ajustes</h1><div id='root'></div></div>"##;

const SETTINGS_JS: &str = r##"var root=document.getElementById('root');
function row(label,control,hint){var r=document.createElement('div');r.className='row';var l=document.createElement('div');l.className='lbl';l.textContent=label;if(hint){var h=document.createElement('div');h.className='hint';h.textContent=hint;l.appendChild(h)}r.append(l,control);root.appendChild(r)}
function sel(key,opts,cur){var s=document.createElement('select');opts.forEach(function(o){var p=document.createElement('option');p.value=o[0];p.textContent=o[1];if(o[0]===cur)p.selected=true;s.appendChild(p)});s.onchange=function(){post({cmd:'set',key:key,value:s.value})};return s}
function chk(key,cur){var c=document.createElement('input');c.type='checkbox';c.checked=!!cur;c.onchange=function(){post({cmd:'set',key:key,value:c.checked})};return c}
function txt(key,cur,ph,num){var t=document.createElement('input');t.type=num?'number':'text';t.value=cur;if(ph)t.placeholder=ph;if(num){t.min=0;t.max=1440;t.style.width='90px'}else{t.style.width='260px'}t.onchange=function(){post({cmd:'set',key:key,value:num?Number(t.value):t.value})};return t}
function btn(label,cmd,red){var b=document.createElement('button');b.className='btn2'+(red?' red':'');b.textContent=label;b.onclick=function(){post({cmd:cmd})};return b}
var col=document.createElement('input');col.type='color';col.value=SET.accent;col.onchange=function(){post({cmd:'set',key:'accent',value:col.value})};
row('Tema',sel('theme',[['dark','Oscuro'],['light','Claro']],SET.theme));
row('Color de acento',col,'Se aplica al instante');
row('Buscador',sel('search',DATA.engines,SET.search),'Para lo que escribes en la barra de direcciones');
row('Página de inicio',txt('homepage',SET.homepage,'vacío = nueva pestaña'),'Debe empezar con http:// o https://');
row('Dormir pestañas inactivas (minutos)',txt('sleep_minutes',SET.sleep_minutes,'',true),'Libera memoria. 0 = nunca. Una pestaña dormida se recarga al abrirla (puede cortar música en segundo plano).');
row('Reabrir pestañas al iniciar',chk('restore_session',SET.restore_session));
row('Mostrar barra de marcadores',chk('bookmarks_bar',SET.bookmarks_bar));
row('Historial',btn('Borrar historial','hist_clear',true));
row('Cookies y caché',btn('Borrar al reiniciar','clear_data',true),'Cierra tus sesiones en los sitios web. Se borran la próxima vez que abras el navegador.');
var ab=document.createElement('div');ab.style.marginTop='28px';
function line(t,link){var p=document.createElement('div');p.style.margin='4px 0';if(link){var a=document.createElement('a');a.className='l';a.textContent=t;a.onclick=function(){post({cmd:'open',text:link})};p.appendChild(a)}else{p.textContent=t}ab.appendChild(p)}
var h1=document.createElement('h1');h1.textContent='Acerca de';ab.appendChild(h1);
line('Utortment '+VER+' - navegador ligero hecho en Rust');
line('Creador: xyvenqorix');
line('GitHub: github.com/MR-Rodolfo','https://github.com/MR-Rodolfo');
line('Web: xyvenqorix.vercel.app','https://xyvenqorix.vercel.app');
line('Código: github.com/MR-Rodolfo/utortment','https://github.com/MR-Rodolfo/utortment');
line('Colaboración: Claude (Anthropic)');
line('Licencia MIT');
root.parentNode.appendChild(ab);"##;

const BOOKMARKS_BODY: &str = r##"<div class='wrap'><h1>Marcadores</h1><input id='s' placeholder='Buscar en marcadores'><div id='list' class='list'></div></div>"##;

const BOOKMARKS_JS: &str = r##"var L=document.getElementById('list');var items=DATA.bookmarks||[];
function draw(f){L.textContent='';var n=0;items.forEach(function(b){var hay=((b.title||'')+' '+b.url).toLowerCase();if(f&&hay.indexOf(f)<0)return;n++;var r=document.createElement('div');r.className='item';var t=document.createElement('div');t.className='t';var a=document.createElement('div');a.className='tt';a.textContent=b.title||b.url;var u=document.createElement('div');u.className='uu';u.textContent=b.url;t.append(a,u);var x=document.createElement('div');x.className='x2';x.textContent='×';x.title='Quitar';x.onclick=function(e){e.stopPropagation();post({cmd:'bm_del',url:b.url});items=items.filter(function(i){return i.url!==b.url});draw(document.getElementById('s').value.toLowerCase())};r.append(t,x);r.onclick=function(){post({cmd:'go',text:b.url})};L.appendChild(r)});if(!n){var e=document.createElement('div');e.className='hint';e.style.padding='18px 8px';e.textContent=items.length?'Sin resultados':'Aún no tienes marcadores. Pulsa la estrella de la barra para guardar una página.';L.appendChild(e)}}
window.__updateDownloads=function(next){items=next||[];draw(document.getElementById('s').value.toLowerCase())};
document.getElementById('s').oninput=function(){draw(this.value.toLowerCase())};draw('');"##;

const HISTORY_BODY: &str = r##"<div class='wrap'><div class='top'><h1>Historial</h1><button class='btn2 red' id='clr'>Borrar historial</button></div><input id='s' placeholder='Buscar en el historial'><div id='list' class='list'></div></div>"##;

const DOWNLOADS_BODY: &str = r##"<div class='wrap'><div class='top'><h1>Descargas</h1><div style='display:flex;gap:8px;flex-wrap:wrap'><button class='btn2' id='toggle-indicator'></button><button class='btn2 red' id='clear-downloads'>Limpiar lista</button></div></div><div class='hint' style='margin-bottom:14px'>Los archivos se guardan en la carpeta Descargas</div><input id='s' placeholder='Buscar descargas'><div id='list' class='list'></div></div>"##;

const DOWNLOADS_JS: &str = r##"var L=document.getElementById('list');var items=DATA.downloads||[];var indicatorVisible=!!DATA.show_download_indicator;
var toggle=document.getElementById('toggle-indicator');function syncToggle(){toggle.textContent=indicatorVisible?'Ocultar indicador del navegador':'Mostrar indicador en el navegador'}syncToggle();
toggle.onclick=function(){indicatorVisible=!indicatorVisible;syncToggle();post({cmd:'toggle_download_indicator'})};
document.getElementById('clear-downloads').onclick=function(){post({cmd:'clear_downloads'})};
function size(n){if(n<1024)return n+' B';if(n<1048576)return (n/1024).toFixed(1)+' KB';if(n<1073741824)return (n/1048576).toFixed(2)+' MB';return (n/1073741824).toFixed(2)+' GB'}
function duration(n){n=Math.max(0,Math.floor(n||0));var h=Math.floor(n/3600),m=Math.floor(n%3600/60),s=n%60;return (h?h+' h ':'')+(m?m+' min ':'')+s+' s'}
function draw(f){L.textContent='';var n=0;items.forEach(function(d){var hay=((d.name||'')+' '+(d.url||'')).toLowerCase();if(f&&hay.indexOf(f)<0)return;n++;
var r=document.createElement('div');r.className='item';var t=document.createElement('div');t.className='t';t.style.minWidth='0';
var tt=document.createElement('div');tt.className='tt';tt.textContent=d.name||'Archivo descargado';
var uu=document.createElement('div');uu.className='uu';uu.textContent=d.path||d.url||'';
var st=document.createElement('div');st.className='d';st.textContent=d.status||'';
t.append(tt,uu,st);
if(d.status==='Descargando'){
 var pct=(d.total&&d.total>0)?Math.min(100,Math.floor(d.bytes*100/d.total)):null;
 var meta=document.createElement('div');meta.className='d';meta.style.marginTop='8px';
 var eta=(d.total&&d.speed>0)?' · Restante: '+duration((d.total-d.bytes)/d.speed):'';
 meta.textContent=size(d.bytes||0)+(d.total?' / '+size(d.total)+' · '+pct+'%':' · tamaño total desconocido')+' · '+size(d.speed||0)+'/s · Transcurrido: '+duration(d.elapsed)+eta;
 var track=document.createElement('div');track.style.cssText='height:7px;background:var(--border);border-radius:8px;overflow:hidden;margin-top:7px;max-width:520px';
 var bar=document.createElement('div');bar.style.cssText='height:100%;background:var(--accent);width:'+(pct===null?'28%':pct+'%')+';transition:width .2s';
 track.appendChild(bar);t.append(meta,track);
}
var actions=document.createElement('div');actions.style.cssText='display:flex;gap:6px;flex-wrap:wrap';
if(d.status==='Descargando'){var cancel=document.createElement('button');cancel.className='btn2';cancel.textContent='Cancelar';cancel.onclick=function(e){e.stopPropagation();post({cmd:'cancel_download',id:d.id})};actions.appendChild(cancel)}
var open=document.createElement('button');open.className='btn2';open.textContent='Abrir archivo';open.disabled=d.status!=='Completada';open.onclick=function(e){e.stopPropagation();post({cmd:'open_download',path:d.path})};
var folder=document.createElement('button');folder.className='btn2';folder.textContent='Abrir carpeta';folder.onclick=function(e){e.stopPropagation();post({cmd:'show_download',path:d.path})};
actions.append(open,folder);if(d.status!=='Descargando'){var remove=document.createElement('button');remove.className='btn2';remove.textContent='Quitar de lista';remove.onclick=function(e){e.stopPropagation();post({cmd:'remove_download',id:d.id})};actions.appendChild(remove)}r.append(t,actions);L.appendChild(r)});
if(!n){var empty=document.createElement('p');empty.className='hint';empty.textContent='Todavía no hay descargas en esta sesión.';L.appendChild(empty)}}
window.__updateDownloads=function(next){items=next||[];draw(document.getElementById('s').value.toLowerCase())};
document.getElementById('s').oninput=function(){draw(this.value.toLowerCase())};draw('');"##;

const HISTORY_JS: &str = r##"var L=document.getElementById('list');var items=DATA.history||[];
function draw(f){L.textContent='';var n=0;items.forEach(function(h){var hay=((h.title||'')+' '+h.url).toLowerCase();if(f&&hay.indexOf(f)<0)return;n++;var r=document.createElement('div');r.className='item';var t=document.createElement('div');t.className='t';var a=document.createElement('div');a.className='tt';a.textContent=h.title||h.url;var u=document.createElement('div');u.className='uu';u.textContent=h.url;t.append(a,u);var d=document.createElement('div');d.className='d';d.textContent=new Date(h.time*1000).toLocaleString();r.append(t,d);r.onclick=function(){post({cmd:'go',text:h.url})};L.appendChild(r)});if(!n){var e=document.createElement('div');e.className='hint';e.style.padding='18px 8px';e.textContent=items.length?'Sin resultados':'El historial está vacío.';L.appendChild(e)}}
document.getElementById('s').oninput=function(){draw(this.value.toLowerCase())};
document.getElementById('clr').onclick=function(){post({cmd:'hist_clear'});items=[];draw('')};draw('');"##;

/// JSON seguro para ponerlo dentro de un <script>.
fn safe_json(v: &Value) -> String {
    serde_json::to_string(v)
        .unwrap_or_else(|_| "null".to_string())
        .replace("</", "<\\/")
        .replace("<!--", "<\\!--")
}

/// Construye una página interna. Devuelve None si el nombre no existe.
pub fn internal_page(
    name: &str,
    s: &Settings,
    bookmarks: &[Bookmark],
    history: &[HistoryItem],
    downloads: &[Value],
    show_download_indicator: bool,
) -> Option<String> {
    let (body, script) = match name {
        "newtab" => (NEWTAB_BODY, NEWTAB_JS),
        "settings" => (SETTINGS_BODY, SETTINGS_JS),
        "bookmarks" => (BOOKMARKS_BODY, BOOKMARKS_JS),
        "history" => (HISTORY_BODY, HISTORY_JS),
        "downloads" => (DOWNLOADS_BODY, DOWNLOADS_JS),
        _ => return None,
    };
    let engines: Vec<Value> = ENGINES.iter().map(|e| json!([e.0, e.1])).collect();
    let hist: Vec<&HistoryItem> = history.iter().take(500).collect();
    let init = json!({
        "data": { "bookmarks": bookmarks, "history": hist, "engines": engines, "downloads": downloads, "show_download_indicator": show_download_indicator },
        "set": s,
        "ver": env!("CARGO_PKG_VERSION"),
    });
    let hotkeys = HOTKEYS.replace(
        "__POST__",
        "function(n){window.ipc.postMessage(JSON.stringify({cmd:'hotkey',name:n}))}",
    );
    let full_script = format!("{hotkeys}\n{script}");
    Some(
        PAGE.replace("__TITLE__", internal_title(name))
            .replace("__VARS__", &vars_css(&s.theme, &s.accent))
            .replace("__BODY__", body)
            .replace("__SCRIPT__", &full_script)
            .replace("__INIT__", &safe_json(&init)),
    )
}
