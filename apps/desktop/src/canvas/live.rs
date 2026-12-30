//! A design seen as fast as the model writes it. What is being written is put over the design in a page that stays open and only
//! changes where the words do, and its picture goes straight to the screen: nothing waits and nothing is kept on the disk. The
//! careful picture (`shot`) is taken when the turn ends.
use super::{studio::Studio, team::Craft, *};
use crate::room::Room;
use bruh_core::{board::{Kind, Piece, design::{self, Format}, layers}, sketch::Sketch};
use serde_json::Value;
use std::{sync::Arc, time::Duration};
use wry::WebView;

/// Said by the page that does the work: one frame for each design, which changes only what is different and says which elements are new.
pub const GLUE: &str = r#"
const bed=`(()=>{${rest}const sig=e=>e.nodeType===1?e.nodeName+'#'+(e.id||'')+'.'+(e.getAttribute('class')||''):e.nodeName;let fresh=[];
const attrs=(a,b)=>{let c=0;for(const x of[...a.attributes])if(!b.hasAttribute(x.name)){a.removeAttribute(x.name);c=1}
 for(const x of b.attributes)if(a.getAttribute(x.name)!==x.value){a.setAttribute(x.name,x.value);if(x.name!=='data-b')c=1}return c};
let added=[];const deep=e=>{let c=0;for(let p=e.parentElement;p&&p!==document.body;p=p.parentElement)if(p.dataset.b!==undefined)c++;return c};
const morph=(a,b)=>{if(attrs(a,b)&&a!==document.body)fresh.push(a);let o=a.firstChild;
 for(let n=b.firstChild,next;n;n=next){next=n.nextSibling;if(n.nodeName==='SCRIPT')continue;
  if(o&&sig(o)===sig(n)){if(n.nodeType===1)morph(o,n);else if(o.data!==n.data){o.data=n.data;fresh.push(a)}o=o.nextSibling;continue}
  let later=false;if(o)for(let k=next;k;k=k.nextSibling)if(sig(k)===sig(o)){later=true;break}
  const c=document.importNode(n,true);if(o&&!later){const d=o;o=o.nextSibling;a.replaceChild(c,d)}else a.insertBefore(c,o);
  if(c.nodeType===1){const all=[c,...c.querySelectorAll('*')];fresh.push(...all);added.push(...all)}else if(c.data&&c.data.trim())fresh.push(a)}
 while(o){const d=o;o=o.nextSibling;d.remove()}};
const brief=t=>{t=(t||'').trim().replace(/\\s+/g,' ');return t.length>34?t.slice(0,34).replace(/\\s+\\S*$/,'')+'…':t};
const all=()=>[...document.body.querySelectorAll('[data-b]')].slice(0,900).map(e=>{const r=e.getBoundingClientRect(),h=e.matches('section,article,header,footer,main,nav,aside,form,div')&&e.querySelector('h1,h2,h3,h4');return{n:+e.dataset.b,tag:e.tagName.toLowerCase(),name:brief(e.getAttribute('aria-label')||(h?h.textContent:'')||e.textContent||e.getAttribute('alt')),x:r.x,y:r.y,w:r.width,h:r.height,d:deep(e)}});
const own=document.getElementById('bruh-still');
addEventListener('load',e=>{if(e.target.nodeName==='IMG')parent.postMessage({bruh:1,again:1},'*')},true);
addEventListener('message',m=>{const g=m.data;if(!g||!g.bruh||!g.text)return;const d=new DOMParser().parseFromString(g.text,'text/html');fresh=[];added=[];
 attrs(document.documentElement,d.documentElement);const css=[...d.querySelectorAll('style')].map(s=>s.textContent);
 d.body.querySelectorAll('style').forEach(s=>s.remove());let had=[...document.head.querySelectorAll('style:not(#bruh-still)')];
 css.forEach((t,i)=>{if(!had[i]){had[i]=document.createElement('style');document.head.insertBefore(had[i],own)}if(had[i].textContent!==t)had[i].textContent=t});had.slice(css.length).forEach(s=>s.remove());
 morph(document.body,d.body);rest();const b=document.body,r=b.getBoundingClientRect(),s=document.documentElement.scrollHeight;let h=r.bottom+(parseFloat(getComputedStyle(b).marginBottom)||0);if(s>innerHeight+1)h=Math.max(h,s);
 parent.postMessage({bruh:1,grown:1,job:g.job,h:Math.ceil(h),found:all(),fresh:[...new Set(fresh)].filter(e=>{const r=e.getBoundingClientRect();return e.isConnected&&e.dataset.b!==undefined&&r.width>8&&r.height>8}).map(e=>+e.dataset.b),added:[...new Set(added)].filter(e=>e.isConnected&&e.dataset.b!==undefined).map(e=>+e.dataset.b)},'*')})})()`;
const beds=new Map();let above=1;
function raise(piece){const b=beds.get(piece);if(b)b.f.style.zIndex=++above}
function live(id,piece,text,w,tall){job=id;let b=beds.get(piece);
 if(!b){if(beds.size>3){const[k,x]=beds.entries().next().value;x.f.remove();beds.delete(k)}
  const f=document.createElement('iframe');f.setAttribute('sandbox','allow-scripts');f.style.cssText='position:absolute;left:0;top:0;border:0;background:#fff;height:'+tall+'px';b={f,born:true};beds.set(piece,b);
  f.srcdoc=dress('<body></body>',tall,false).replace(/<script>[^]*?<\/script>/g,'').replace('</head>','<style id="bruh-still">*,*::before,*::after{animation-duration:.001s!important;animation-delay:0s!important;animation-iteration-count:1!important;transition:none!important}</style></head>').replace('</body>',()=>'<script>'+bed+'<\/script></body>');
  addEventListener('message',m=>{const d=m.data;if(!d||d.bruh!==1||m.source!==f.contentWindow)return;if(d.again)return say({k:'again',piece});
   if(d.grown){f.style.height=Math.max(b.tall,d.h)+'px';const born=b.born;b.born=false;say({k:'grown',job:d.job,h:d.h,found:d.found,fresh:d.fresh,added:d.added,born})}});
  f.onload=()=>{b.ready=true;b.give()};b.give=()=>f.contentWindow.postMessage({bruh:1,job:b.job,text:b.text},'*');document.body.append(f)}
 b.job=id;b.tall=tall;b.text=dress(text,tall,false);b.f.style.width=w+'px';b.f.style.zIndex=++above;if(b.ready)b.give()}
"#;

/// Something being written on a design that is already on the canvas, until it is done for good.
pub struct Stroke { id: String, piece: String, input: Value }

/// What is being written goes to the canvas before it is whole.
pub fn sketch(room: &mut Room, all: &[Sketch], cx: &mut Context<Room>) {
    let state = &mut room.parts.canvas;
    let Some(s) = &mut state.studio else { return };
    if !s.ready { return; }
    let mut news = false;
    for one in all {
        // Told already as it is.
        let long = one.raw.len();
        if s.heard.get(&one.id) == Some(&long) { continue; }
        s.heard.insert(one.id.clone(), long);
        let input = one.input();
        // It was done before its last words were heard.
        if s.applied.contains(&input) { continue; }
        (s.touched, news) = (true, true);
        let craft = Craft::guess(&one.tool, &input);
        match one.tool.as_str() {
            "edit_design" => if let Some(id) = input["id"].as_str().filter(|id| s.board.piece(id).is_some_and(|p| !p.locked)).map(str::to_owned) {
                s.point_edit(craft, &id, &input);
                match s.strokes.iter_mut().find(|k| k.id == one.id) { Some(k) => k.input = input, None => s.strokes.push(Stroke { id: one.id.clone(), piece: id.clone(), input }) }
                state.ui.shots.playing.remove(&id);
                lay(s, &mut state.ui.shots.drafts, &id);
            },
            "add_design" => {
                let old = input["replace"].as_str().filter(|id| s.board.piece(id).is_some()).map(str::to_owned);
                let id = match old.or_else(|| s.coming.iter().find(|c| c.0 == one.id).map(|c| c.1.clone())) {
                    Some(id) => id,
                    None => {
                        // Its place is taken once it says what it is.
                        let Some(name) = input["name"].as_str().filter(|_| !input["html"].is_null()) else { continue };
                        let format = Format::told(input["format"].as_str().unwrap_or(""));
                        let (w, h) = format.size();
                        let mut piece = Piece::new(Kind::Page, name, 0.0, 0.0, w, h);
                        (piece.x, piece.y) = s.board.place(w, h, None, false);
                        let id = piece.id.clone();
                        s.coming.push((one.id.clone(), id.clone()));
                        s.adjust(|b| b.pieces.push(piece));
                        s.aim = Some(studio::Aim::Fit(false));
                        id
                    }
                };
                if let Some(page) = input["html"].as_str().and_then(seen) { state.ui.shots.drafts.insert(id.clone(), page); }
                s.point(craft, &id, None);
            }
            _ => {}
        }
    }
    s.heard.retain(|id, _| all.iter().any(|x| x.id == *id));
    if news { cx.notify(); }
}
/// The page as far as it is written. Its styles come first: until there is something to put in it, the colours it is going to have.
fn seen(html: &str) -> Option<String> {
    if let Some(page) = design::page(html, false) { return Some(page); }
    let low = html.to_ascii_lowercase();
    if !low.contains("<style") || low.contains("</head") { return None; }
    let colours: String = layers::variables(&format!("{html}}}</style>")).into_iter().take(12).filter(|(_, v)| tint(v))
        .map(|(name, value)| format!("<div style=\"width:150px;font:500 15px -apple-system,system-ui,sans-serif;color:#77716a\"><div style=\"height:150px;border-radius:20px;border:1px solid #0001;margin-bottom:10px;background:{value}\"></div>{}</div>", name.trim_start_matches('-'))).collect();
    (!colours.is_empty()).then(|| format!("<!doctype html><html><body style=\"margin:0;background:#fff\"><div style=\"display:flex;flex-wrap:wrap;gap:24px;padding:72px\">{colours}</div></body></html>"))
}
/// Whether a value is a colour, whole.
fn tint(value: &str) -> bool {
    let v = value.trim();
    let hex = v.strip_prefix('#').is_some_and(|h| matches!(h.len(), 3 | 4 | 6 | 8) && h.chars().all(|c| c.is_ascii_hexdigit()));
    hex || ["rgb(", "rgba(", "hsl(", "hsla(", "oklch("].iter().any(|k| v.starts_with(k)) && v.ends_with(')') && !v.contains(['"', '<', ';'])
}
/// The design with everything that is being written on it, in order: two changes may be written before the first is done.
fn lay(s: &Studio, drafts: &mut std::collections::HashMap<String, String>, id: &str) {
    let Some(p) = s.board.piece(id) else { return };
    let mut html = None;
    for k in s.strokes.iter().filter(|k| k.piece == id) {
        if let Some(next) = grown(html.as_deref().unwrap_or(&p.html), &k.input) { html = Some(next); }
    }
    match html { Some(html) => { drafts.insert(id.into(), html); } None => { drafts.remove(id); } }
}
/// The design with as much of the operations as can be done.
fn grown(html: &str, input: &Value) -> Option<String> {
    let all = input["operations"].as_array()?;
    let mut ops: Vec<layers::Op> = all.iter().map_while(|op| serde_json::from_value(op.clone()).ok()).collect();
    if let Some(layers::Op::Insert { html, .. } | layers::Op::Replace { html, .. }) = ops.last_mut() { html.truncate(clean(html)); *html = layers::closed(html); }
    // The last one may name a layer that is still half written.
    while !ops.is_empty() { match layers::edit(html, &ops) { Ok(next) => return Some(next), Err(_) => { ops.pop(); } } }
    None
}
/// Up to where a fragment has no tag left open half way.
fn clean(html: &str) -> usize { match html.rfind('<') { Some(at) if !html[at..].contains('>') => at, _ => html.len() } }

/// A tool did what it asked on a design. What was not seen as it was written, because its client says it all at once, is shown
/// growing for a moment: the design is already done and nobody waits for it.
pub fn applied(room: &mut Room, id: &str, was: &str, input: &Value, cx: &mut Context<Room>) {
    let state = &mut room.parts.canvas;
    let Some(s) = &mut state.studio else { return };
    let shots = &mut state.ui.shots;
    s.applied.push_back(input.clone());
    if s.applied.len() > 8 { s.applied.pop_front(); }
    let stroke = s.strokes.iter().position(|k| k.piece == id && k.input == *input).or_else(|| s.strokes.iter().position(|k| k.piece == id));
    let seen = stroke.map(|at| s.strokes.remove(at)).is_some() || shots.drafts.contains_key(id) && !shots.playing.contains_key(id);
    shots.playing.remove(id);
    lay(s, &mut shots.drafts, id);
    if seen || cx.reduce_motion() || !s.drawing { return; }
    let (board, id, was, input) = (s.board.id.clone(), id.to_owned(), was.to_owned(), input.clone());
    let steps = (weight(&input) / 160).clamp(3, 14);
    // From the first moment, so the whole one is not seen before it grows.
    if let Some(first) = step(&was, &input, 1.0 / steps as f64) { shots.drafts.insert(id.clone(), first); }
    let task = cx.spawn({ let id = id.clone(); async move |this, cx| {
        for n in 2..=steps {
            cx.background_executor().timer(Duration::from_millis(32)).await;
            let shown = desks::within(&this, cx, &board, |room, cx| {
                let shots = &mut room.parts.canvas.ui.shots;
                if n == steps { shots.drafts.remove(&id); } else if let Some(next) = step(&was, &input, n as f64 / steps as f64) { shots.drafts.insert(id.clone(), next); }
                cx.notify();
            });
            if shown.is_none() { return; }
        }
        let _ = desks::within(&this, cx, &board, |room, _| { room.parts.canvas.ui.shots.playing.remove(&id); });
    } });
    shots.playing.insert(id, task);
}
fn step(was: &str, input: &Value, share: f64) -> Option<String> {
    let part = upto(input, share);
    match part["html"].as_str() { Some(html) => seen(html), None => grown(was, &part) }
}
/// How much there is to write.
fn weight(input: &Value) -> usize { input["html"].as_str().map_or(0, str::len) + input["operations"].as_array().into_iter().flatten().map(heavy).sum::<usize>() }
fn heavy(op: &Value) -> usize { 60 + op["html"].as_str().map_or(0, str::len) }
/// The input as it was when that share of it was written.
fn upto(input: &Value, share: f64) -> Value {
    let cut = |html: &str, left: usize| { let mut at = left.min(html.len()); while !html.is_char_boundary(at) { at -= 1; } html[..at].to_owned() };
    let mut left = (weight(input) as f64 * share) as usize;
    let mut out = input.clone();
    if let Some(html) = input["html"].as_str() { out["html"] = cut(html, left).into(); return out; }
    let mut done = vec![];
    for op in input["operations"].as_array().into_iter().flatten() {
        let much = heavy(op);
        if much > left {
            if let Some(html) = op["html"].as_str().filter(|_| left > 60) { let mut part = op.clone(); part["html"] = cut(html, left - 60).into(); done.push(part); }
            break;
        }
        left -= much;
        done.push(op.clone());
    }
    out["operations"] = done.into();
    out
}

/// The top of what the page shows, as the screen wants it: two dots for each point.
#[cfg(target_os = "macos")]
pub fn snap(view: &WebView, (w, h): (f64, f64), across: f64, done: impl Fn(Option<Arc<RenderImage>>) + 'static) { part(view, (0.0, 0.0, w, h), across * 2.0, done) }
/// A part of it, that many dots wide. The page draws it again at that size: its letters and its curves are as sharp as they can be.
#[cfg(target_os = "macos")]
pub fn part(view: &WebView, (x, y, w, h): (f64, f64, f64, f64), dots: f64, done: impl Fn(Option<Arc<RenderImage>>) + 'static) {
    use block2::RcBlock;
    use objc2::{AnyThread, class, msg_send, rc::Retained, runtime::AnyObject};
    use objc2_app_kit::{NSBitmapFormat, NSBitmapImageRep, NSDeviceRGBColorSpace, NSGraphicsContext, NSImage};
    use objc2_foundation::{NSNumber, NSPoint, NSRect, NSSize};
    use wry::WebViewExtMacOS;
    let web = view.webview();
    let (wide, tall) = (dots.round().max(1.0) as isize, (dots * h / w).round().max(1.0) as isize);
    let block = RcBlock::new(move |image: *mut NSImage, _: *mut AnyObject| {
        let made = (|| {
            // SAFETY: WebKit hands over an image that lives while this runs, or nothing.
            let image = unsafe { image.as_ref() }?;
            // SAFETY: a bitmap of its own memory, read once whole with exactly its size.
            let mut dots = unsafe {
                let rep = NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bitmapFormat_bytesPerRow_bitsPerPixel(
                    NSBitmapImageRep::alloc(), std::ptr::null_mut(), wide, tall, 8, 4, true, false, NSDeviceRGBColorSpace, NSBitmapFormat::empty(), wide * 4, 32)?;
                let paper = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep)?;
                NSGraphicsContext::saveGraphicsState_class();
                NSGraphicsContext::setCurrentContext(Some(&paper));
                image.drawInRect(NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(wide as f64, tall as f64)));
                NSGraphicsContext::restoreGraphicsState_class();
                std::slice::from_raw_parts(rep.bitmapData(), (wide * tall * 4) as usize).to_vec()
            };
            for dot in dots.chunks_exact_mut(4) { dot.swap(0, 2); }
            Some(Arc::new(RenderImage::new(vec![image::Frame::new(image::RgbaImage::from_raw(wide as u32, tall as u32, dots)?)])))
        })();
        done(made);
    });
    // SAFETY: a configuration made here, and the selectors of WKSnapshotConfiguration and WKWebView with their own types.
    unsafe {
        let config: Retained<AnyObject> = msg_send![class!(WKSnapshotConfiguration), new];
        let width = NSNumber::new_f64(dots / 2.0);
        let _: () = msg_send![&*config, setSnapshotWidth: &*width];
        let _: () = msg_send![&*config, setRect: NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))];
        let _: () = msg_send![&*web, takeSnapshotWithConfiguration: &*config, completionHandler: &*block];
    }
}
/// Only the whole of it can be taken there.
#[cfg(not(target_os = "macos"))]
pub fn part(_: &WebView, _: (f64, f64, f64, f64), _: f64, done: impl Fn(Option<Arc<RenderImage>>) + 'static) { done(None); }
/// WebView2 takes all it shows: what is under the design is cut.
#[cfg(not(target_os = "macos"))]
pub fn snap(view: &WebView, (w, h): (f64, f64), across: f64, done: impl Fn(Option<Arc<RenderImage>>) + 'static) {
    super::shot::picture(view, across, move |png| done(png.and_then(|png| {
        let mut all = image::load_from_memory(&png).ok()?.into_rgba8();
        let tall = ((all.width() as f64 * h / w).round() as u32).clamp(1, all.height());
        let mut cut = image::imageops::crop(&mut all, 0, 0, w_of(&png)?, tall).to_image();
        for dot in cut.pixels_mut() { dot.0.swap(0, 2); }
        Some(Arc::new(RenderImage::new(vec![image::Frame::new(cut)])))
    })));
}
#[cfg(not(target_os = "macos"))]
fn w_of(png: &[u8]) -> Option<u32> { image::ImageReader::new(std::io::Cursor::new(png)).with_guessed_format().ok()?.into_dimensions().ok().map(|d| d.0) }

#[cfg(test)]
mod tests {
    use super::{clean, grown, seen, step, tint, upto, weight};
    use serde_json::json;
    const PAGE: &str = "<!doctype html><html><body><main id=\"m\"></main><p id=\"p\">a</p></body></html>";
    #[test]
    fn what_is_being_written_is_already_on_the_design() {
        let part = json!({"operations": [{"op": "set_text", "layer": "p", "text": "Hola"}, {"op": "insert", "layer": "m", "html": "<h1 id=\"t\">Caf</h1><di"}]});
        let page = grown(PAGE, &part).unwrap();
        assert!(page.contains(">Hola</p>") && page.contains("<h1 id=\"t\">Caf</h1></main>"), "{page}");
        // A block is seen from its first words, long before it is closed.
        let part = json!({"operations": [{"op": "insert", "layer": "m", "html": "<div id=\"t\"><p>Pan de <b>hoy</b> y <svg viewBox=\"0 0 9 9\"><path d=\"M0 0\"/><ci"}]});
        assert!(grown(PAGE, &part).unwrap().contains("<path d=\"M0 0\"/></svg></p></div></main>"));
        // An operation that has only begun waits, and so does a layer half named.
        assert!(grown(PAGE, &json!({"operations": [{"op": "insert", "layer": "m"}]})).is_none());
        assert!(grown(PAGE, &json!({"operations": [{"op": "set_text", "layer": "p", "text": "B"}, {"op": "remove", "layer": "nad"}]})).unwrap().contains(">B</p>"));
        assert!(grown(PAGE, &json!({})).is_none());
        assert_eq!((clean("<p>a</p><b"), clean("<p>a"), clean("a")), (8, 4, 1));
    }
    #[test]
    fn while_only_its_styles_are_written_its_colours_are_seen() {
        let head = "<!doctype html><html><head><title>A</title><style>:root{--papel:#f7f2ea;--aire:24px;--fuego:#c2571f;--ti";
        let page = seen(head).unwrap();
        assert!(page.contains("background:#f7f2ea") && page.contains(">fuego</div>") && !page.contains("aire"), "{page}");
        assert!(seen("<!doctype html><html><head><style>").is_none() && !tint("#c2") && tint("rgb(1 2 3)") && !tint("24px"));
        assert_eq!(seen(PAGE).as_deref(), Some(PAGE));
    }
    #[test]
    fn what_came_at_once_grows_to_the_same() {
        let input = json!({"operations": [{"op": "insert", "layer": "m", "html": "<h1>Café de aquí</h1><p>Año</p>"}, {"op": "remove", "layer": "p"}]});
        let steps: Vec<usize> = (1..=20).map(|n| step(PAGE, &input, n as f64 / 20.0).map_or(0, |p| p.matches('<').count())).collect();
        assert!(steps[2] < steps[12], "{steps:?}");
        assert_eq!(upto(&input, 1.0), input);
        assert!(weight(&input) > 120);
        let whole = json!({"html": PAGE});
        assert_eq!((step("", &whole, 1.0).as_deref(), step("", &whole, 0.2)), (Some(PAGE), None));
    }
}
