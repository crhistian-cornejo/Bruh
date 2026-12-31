// The design mode, inside the page: what the pointer is on is outlined, what is pressed is chosen, and beside it a small card takes a
// comment and changes how it looks, live. It keeps nothing: the window has the notes and says them again after each load.
//
// The page is not trusted and lives in the same world. What this draws goes in a closed shadow, text of the page is only ever put as
// text, only what a person does with their hands counts (`isTrusted`), and each message begins with a word the page never sees.
(() => {
  if (window.__bruhDesign) return;
  const handler = window.webkit?.messageHandlers?.ipc || window.chrome?.webview;
  if (!handler) return;
  const WORD = '%word%', post = handler.postMessage.bind(handler), quoted = JSON.stringify.bind(JSON);
  const shadow = Element.prototype.attachShadow, listen = window.addEventListener.bind(window);
  // Written by hand: with an object, a `toJSON` the page may have put on every object would be called.
  const say = (kind, more = '') => { if (on || seen) post(WORD + '{"k":' + quoted(kind) + more + '}') };

  // `seen`: with the mode off, the notes of the page still have their signs on it, to be read.
  let on = false, seen = false, words = {}, still = false, scale = 1;
  // `marks`, as the window says them. `cur`, what the card is on. `hover`, what the pointer is on.
  // `at`, where the pointer was when the parent of what is under it was asked for: it stays lit until the pointer moves.
  let marks = [], cur = null, hover = null, at = null, seq = 0, ack = 0, rev = -1;
  // What is changed on the page now: { el, prop, back }, to put it as it was.
  let live = [];
  const found = new Map();

  // MARK: Elements

  const cut = (text, most) => { text = String(text ?? '').replace(/\s+/g, ' ').trim(); return text.length > most ? text.slice(0, most - 1) + '…' : text };
  const label = el => { let s = el.tagName.toLowerCase(); if (el.id) s += '#' + el.id; else if (el.classList[0]) s += '.' + el.classList[0]; return cut(s, 44) };
  const named = el => cut(el.getAttribute('aria-label') || el.innerText || el.getAttribute('alt') || el.getAttribute('placeholder') || '', 100);
  const only = sel => { try { return document.querySelectorAll(sel).length === 1 } catch { return false } };
  /// The shortest way down to it that says only it, so it is found again after a load.
  const path = el => {
    const out = [];
    for (let e = el; e && e.nodeType === 1; e = e.parentElement) {
      if (e.id && only('#' + CSS.escape(e.id))) { out.unshift('#' + CSS.escape(e.id)); break }
      let s = e.tagName.toLowerCase();
      if (e !== document.body && e !== document.documentElement) {
        s += [...e.classList].slice(0, 2).map(c => '.' + CSS.escape(c)).join('');
        const same = e.parentElement ? [...e.parentElement.children].filter(o => o.tagName === e.tagName) : [];
        if (same.length > 1) s += ':nth-of-type(' + (same.indexOf(e) + 1) + ')';
      }
      out.unshift(s);
      if (only(out.join(' > '))) break;
    }
    return out.join(' > ');
  };
  const markup = el => { const whole = el.childElementCount > 60 ? el.cloneNode(false).outerHTML : el.outerHTML; return whole.length > 1200 ? whole.slice(0, 1200) + '…' : whole };
  /// The words of its own, when they are one piece: a title with an icon beside has them, a paragraph with links in it does not.
  const own = el => { const all = [...el.childNodes].filter(n => n.nodeType === 3 && n.data.trim()); return all.length === 1 && !/^(script|style|textarea|select)$/i.test(el.tagName) ? all[0] : null };
  const bare = el => /^(img|video|canvas|svg|iframe|picture|hr|input)$/i.test(el.tagName) || el.namespaceURI !== 'http://www.w3.org/1999/xhtml';

  // MARK: What can be changed

  const px = v => /^-?[\d.]+px$/.test(v) ? Math.round(parseFloat(v) * 100) / 100 + 'px' : v;
  const pair = (a, b) => px(a) === px(b) ? px(a) : px(a) + ' ' + px(b);
  const pen = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
  /// Any colour of CSS as #rrggbb, with how solid it is. The canvas knows them all.
  const colour = css => {
    if (!pen) return { hex: '#000000', alpha: 1 };
    pen.canvas.width = pen.canvas.height = 1; pen.fillStyle = '#000'; pen.fillStyle = css; pen.fillRect(0, 0, 1, 1);
    const [r, g, b, a] = pen.getImageData(0, 0, 1, 1).data;
    return { hex: '#' + [r, g, b].map(n => n.toString(16).padStart(2, '0')).join(''), alpha: a / 255 };
  };
  const shown = css => { const c = colour(css); return c.alpha === 0 ? 'transparent' : c.alpha > 0.99 ? c.hex : css };
  const spaced = el => /flex|grid/.test(getComputedStyle(el).display) ? 'gap' : 'margin-bottom';
  const PROPS = {
    'text': el => own(el)?.data.replace(/\s+/g, ' ').trim() ?? '',
    'color': el => shown(getComputedStyle(el).color),
    'background-color': el => shown(getComputedStyle(el).backgroundColor),
    'font-size': el => px(getComputedStyle(el).fontSize),
    'font-weight': el => getComputedStyle(el).fontWeight,
    'padding-block': el => { const s = getComputedStyle(el); return pair(s.paddingTop, s.paddingBottom) },
    'padding-inline': el => { const s = getComputedStyle(el); return pair(s.paddingLeft, s.paddingRight) },
    'gap': el => { const s = getComputedStyle(el); return pair(s.rowGap === 'normal' ? '0px' : s.rowGap, s.columnGap === 'normal' ? '0px' : s.columnGap) },
    'margin-bottom': el => px(getComputedStyle(el).marginBottom),
    'border-radius': el => px(getComputedStyle(el).borderTopLeftRadius),
    'text-align': el => { const s = getComputedStyle(el), v = s.textAlign, left = s.direction !== 'rtl'; return v === 'start' || v === '-webkit-auto' ? (left ? 'left' : 'right') : v === 'end' ? (left ? 'right' : 'left') : v.replace('-webkit-', '') },
  };
  const read = (el, prop) => { try { return PROPS[prop](el) } catch { return '' } };
  const put = (el, prop, value) => {
    let one = live.find(l => l.el === el && l.prop === prop);
    if (prop === 'text') {
      const node = one?.node?.isConnected ? one.node : own(el);
      if (!node) return false;
      const [, lead, tail] = /^(\s*)[^]*?(\s*)$/.exec(node.data);
      if (!one) live.push(one = { el, prop, back: node.data });
      one.node = node; one.last = lead + value + tail;
      if (node.data !== one.last) node.data = one.last;
      return true;
    }
    if (!Object.hasOwn(PROPS, prop) || !CSS.supports(prop, value)) return false;
    if (!one) live.push(one = { el, prop, back: [el.style.getPropertyValue(prop), el.style.getPropertyPriority(prop)] });
    // Over what the sheets of the page say, even when they insist.
    el.style.setProperty(prop, value, 'important');
    return true;
  };
  /// Back to how it was. The words stay when it is done: by then they may be the ones the source has.
  const undo = (one, done) => {
    if (one.prop === 'text') { if (!done && one.node?.isConnected && one.node.data === one.last) one.node.data = one.back }
    else if (one.back[0]) one.el.style.setProperty(one.prop, one.back[0], one.back[1]); else one.el.style.removeProperty(one.prop);
    if (one.el.getAttribute('style') === '') one.el.removeAttribute('style');
  };

  // MARK: What it draws

  const SVG = 'http://www.w3.org/2000/svg';
  const ICONS = {
    up: 'M205.66,117.66a8,8,0,0,1-11.32,0L136,59.31V216a8,8,0,0,1-16,0V59.31L61.66,117.66a8,8,0,0,1-11.32-11.32l72-72a8,8,0,0,1,11.32,0l72,72A8,8,0,0,1,205.66,117.66Z',
    shut: 'M205.66,194.34a8,8,0,0,1-11.32,11.32L128,139.31,61.66,205.66a8,8,0,0,1-11.32-11.32L116.69,128,50.34,61.66A8,8,0,0,1,61.66,50.34L128,116.69l66.34-66.35a8,8,0,0,1,11.32,11.32L139.31,128Z',
    done: 'M229.66,77.66l-128,128a8,8,0,0,1-11.32,0l-56-56a8,8,0,0,1,11.32-11.32L96,188.69,218.34,66.34a8,8,0,0,1,11.32,11.32Z',
    back: 'M224,128a96,96,0,0,1-94.71,96H128A95.38,95.38,0,0,1,62.1,197.8a8,8,0,0,1,11-11.63A80,80,0,1,0,71.43,71.39a3.07,3.07,0,0,1-.26.25L44.59,96H72a8,8,0,0,1,0,16H24a8,8,0,0,1-8-8V56a8,8,0,0,1,16,0V85.8L60.25,60A96,96,0,0,1,224,128Z',
    drop: 'M216,48H176V40a24,24,0,0,0-24-24H104A24,24,0,0,0,80,40v8H40a8,8,0,0,0,0,16h8V208a16,16,0,0,0,16,16H192a16,16,0,0,0,16-16V64h8a8,8,0,0,0,0-16ZM96,40a8,8,0,0,1,8-8h48a8,8,0,0,1,8,8v8H96Zm96,168H64V64H192ZM112,104v64a8,8,0,0,1-16,0V104a8,8,0,0,1,16,0Zm48,0v64a8,8,0,0,1-16,0V104a8,8,0,0,1,16,0Z',
    more: 'M213.66,101.66l-80,80a8,8,0,0,1-11.32,0l-80-80A8,8,0,0,1,53.66,90.34L128,164.69l74.34-74.35a8,8,0,0,1,11.32,11.32Z',
    left: 'M32,64a8,8,0,0,1,8-8H216a8,8,0,0,1,0,16H40A8,8,0,0,1,32,64Zm8,48H168a8,8,0,0,0,0-16H40a8,8,0,0,0,0,16Zm176,24H40a8,8,0,0,0,0,16H216a8,8,0,0,0,0-16Zm-48,40H40a8,8,0,0,0,0,16H168a8,8,0,0,0,0-16Z',
    center: 'M32,64a8,8,0,0,1,8-8H216a8,8,0,0,1,0,16H40A8,8,0,0,1,32,64ZM64,96a8,8,0,0,0,0,16H192a8,8,0,0,0,0-16Zm152,40H40a8,8,0,0,0,0,16H216a8,8,0,0,0,0-16Zm-24,40H64a8,8,0,0,0,0,16H192a8,8,0,0,0,0-16Z',
    right: 'M32,64a8,8,0,0,1,8-8H216a8,8,0,0,1,0,16H40A8,8,0,0,1,32,64ZM216,96H88a8,8,0,0,0,0,16H216a8,8,0,0,0,0-16Zm0,40H40a8,8,0,0,0,0,16H216a8,8,0,0,0,0-16Zm0,40H88a8,8,0,0,0,0,16H216a8,8,0,0,0,0-16Z',
    justify: 'M32,64a8,8,0,0,1,8-8H216a8,8,0,0,1,0,16H40A8,8,0,0,1,32,64ZM216,96H40a8,8,0,0,0,0,16H216a8,8,0,0,0,0-16Zm0,40H40a8,8,0,0,0,0,16H216a8,8,0,0,0,0-16Zm0,40H40a8,8,0,0,0,0,16H216a8,8,0,0,0,0-16Z',
  };
  const STYLE = `
    :host { all: initial }
    * { box-sizing: border-box; margin: 0 }
    .outline { display: none; position: absolute; pointer-events: none; border-radius: 3px; outline: 1.5px solid #161616; box-shadow: 0 0 0 3px rgba(255,255,255,.9), 0 0 0 4px rgba(0,0,0,.18) }
    .outline.over { outline-style: dashed; outline-width: 1px }
    .tag { display: none; position: absolute; pointer-events: none; padding: 3px 7px; border-radius: 6px; background: #161616; color: #fff; font: 500 11px/14px var(--font); white-space: nowrap; transform-origin: 0 0 }
    .tag span { opacity: .66; margin-left: 6px; font-variant-numeric: tabular-nums }
    .pin { position: absolute; pointer-events: auto; cursor: pointer; min-width: 22px; height: 22px; padding: 0 6px; border: 0; border-radius: 11px 11px 11px 4px; background: var(--main); color: var(--on-main); font: 600 11px/22px var(--font); text-align: center; font-variant-numeric: tabular-nums; box-shadow: 0 0 0 2px #fff, 0 1px 5px 1px rgba(0,0,0,.28); transform-origin: 50% 50% }
    .pin.sent { background: var(--float); color: var(--ink) }
    .pin:focus-visible { outline: 2px solid var(--ink); outline-offset: 3px }
    .note { pointer-events: auto; width: max-content; max-width: 300px; max-height: 320px; overflow-y: auto; overscroll-behavior: contain; padding: 10px 12px; border-radius: 12px; border: 1px solid var(--line); background: var(--float); color: var(--ink); font: 400 12px/16px var(--font); -webkit-font-smoothing: antialiased; box-shadow: 0 8px 24px rgba(0,0,0,.16), 0 1px 3px rgba(0,0,0,.08); cursor: default; animation: come .14s cubic-bezier(.2,.8,.2,1) }
    .still .note { animation: none }
    .note .top { display: flex; align-items: flex-start; gap: 10px } .note .top > div { flex: 1; min-width: 0 }
    .note .top button.tool { width: 22px; height: 22px; padding: 4px; margin: -2px -9px -2px 0 } .note .top button.tool:last-child { margin-right: -5px }
    .note p { font-size: 13px; line-height: 18px; white-space: pre-wrap; overflow-wrap: anywhere }
    .note .state { color: var(--soft); margin-top: 2px }
    .note .diff { display: flex; align-items: center; gap: 5px; min-height: 22px; white-space: nowrap }
    .note .top + .diff { margin-top: 4px }
    .note .diff.words { align-items: flex-start; white-space: normal; padding: 3px 0 } .note .diff.words label { width: auto } .note .diff.words span { flex: 1; overflow-wrap: anywhere } .note .diff.words s, .note .diff.words ins { display: block }
    .note .diff > * { min-width: 0; overflow: hidden; text-overflow: ellipsis }
    .note .diff label { flex: none; color: var(--soft) } .note s { color: var(--wrong) } .note ins { color: var(--good); text-decoration: none }
    .note .diff i { flex: none; width: 10px; height: 10px; border-radius: 3px; box-shadow: inset 0 0 0 1px var(--edge) }
    .note .diff button.tool { width: 22px; height: 22px; padding: 4px; margin: 0 -5px 0 auto }
    .seat { position: absolute }
    .card { pointer-events: auto; width: 268px; max-height: var(--room); overflow-y: auto; overscroll-behavior: contain; padding: 8px; border-radius: 14px; border: 1px solid var(--line); background: var(--float); color: var(--ink); font: 400 12px/16px var(--font); -webkit-font-smoothing: antialiased; box-shadow: 0 10px 30px rgba(0,0,0,.16), 0 1px 3px rgba(0,0,0,.08); transform-origin: 0 0; cursor: default; user-select: none; -webkit-user-select: none }
    .card.new { animation: come .16s cubic-bezier(.2,.8,.2,1) }
    @keyframes come { from { opacity: 0; translate: 0 5px } }
    .still .card { animation: none }
    .head { display: flex; align-items: center; gap: 2px; height: 26px; margin-bottom: 6px; padding-left: 6px }
    .head b { flex: 1; min-width: 0; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap }
    button.tool { flex: none; width: 26px; height: 26px; padding: 6px; border: 0; border-radius: 13px; background: none; color: var(--soft); cursor: pointer }
    [hidden] { display: none !important }
    button.tool:hover, button.tool:focus-visible { background: var(--lift); color: var(--ink); outline: 0 }
    svg { display: block; width: 14px; height: 14px; fill: currentColor }
    textarea, input, select { font: inherit; color: inherit; border: 0; border-radius: 8px; background: var(--lift); outline: 0; width: 100%; height: 28px; padding: 6px 8px; -webkit-appearance: none; appearance: none; user-select: text; -webkit-user-select: text }
    textarea { display: block; resize: none; overflow: hidden; height: auto; min-height: 28px }
    textarea.say { padding: 8px; min-height: 48px; border-radius: 9px; margin-bottom: 6px; font-size: 13px; line-height: 17px }
    textarea:focus, input:focus, select:focus { box-shadow: inset 0 0 0 1px var(--faint) }
    ::placeholder { color: var(--faint); opacity: 1 }
    button.chat { display: block; width: 100%; height: 30px; margin-bottom: 8px; border: 0; border-radius: 9px; background: var(--main); color: var(--on-main); font: 600 12px/30px var(--font); text-align: center; cursor: pointer }
    button.chat:hover { opacity: .9 } button.chat:focus-visible { outline: 2px solid var(--ink); outline-offset: 2px }
    .bad { box-shadow: inset 0 0 0 1px var(--wrong) !important }
    .row { display: grid; grid-template-columns: 74px 1fr; align-items: center; min-height: 28px; margin-top: 4px }
    .row > label { padding-left: 6px; color: var(--soft); white-space: nowrap; overflow: hidden; text-overflow: ellipsis }
    .row.changed > label { color: var(--ink); font-weight: 600 }
    .row > div { display: flex; gap: 4px; min-width: 0 }
    .tint { position: relative; flex: 1; min-width: 0 }
    .tint input[type=text] { padding-left: 30px }
    .tint input[type=color] { position: absolute; left: 6px; top: 6px; width: 16px; height: 16px; padding: 0; border-radius: 5px; background: none; cursor: pointer; opacity: 0 }
    .tint i { position: absolute; left: 6px; top: 6px; width: 16px; height: 16px; border-radius: 5px; box-shadow: inset 0 0 0 1px var(--edge); pointer-events: none }
    .value { position: relative; flex: 1; min-width: 0 }
    .value input { padding-right: 24px } .value.side input { padding-left: 24px } .value select { padding-right: 22px; cursor: pointer }
    .value i, .value em { position: absolute; top: 6px; font-style: normal; color: var(--faint); pointer-events: none } .value i { left: 9px } .value em { right: 8px }
    .value svg { position: absolute; right: 7px; top: 9px; width: 10px; height: 10px; color: var(--soft); pointer-events: none }
    .way { flex: 1; display: flex; padding: 2px; border-radius: 8px; background: var(--lift) }
    .way button { flex: 1; height: 24px; display: grid; place-items: center; border: 0; border-radius: 6px; background: none; color: var(--soft); cursor: pointer }
    .way button:hover { color: var(--ink) }
    .way button.yes { background: var(--float); color: var(--ink); box-shadow: 0 0 0 .5px var(--edge), 0 1px 2px rgba(0,0,0,.12) }
    .way button:focus-visible { outline: 1px solid var(--faint) }`;
  const make = (tag, kind, ...inside) => { const e = document.createElement(tag); if (kind) e.className = kind; e.append(...inside); return e };
  const icon = name => { const s = document.createElementNS(SVG, 'svg'), p = document.createElementNS(SVG, 'path'); s.setAttribute('viewBox', '0 0 256 256'); p.setAttribute('d', ICONS[name]); s.append(p); return s };
  /// A sheet of its own: with a `<style>`, the policy of a page could refuse it.
  const sheet = text => { const s = new CSSStyleSheet(); s.replaceSync(text); return s };

  let host = null, root = null, layer = null, over = null, picked = null, tag = null, card = null, pins = null, ground = null;
  const build = () => {
    if (host) return;
    host = document.createElement('bruh-design');
    root = shadow.call(host, { mode: 'closed' });
    try { root.adoptedStyleSheets = [sheet(STYLE)] } catch { root.append(make('style', '', STYLE)) }
    layer = make('div'); pins = make('div');
    over = make('div', 'outline over'); picked = make('div', 'outline'); tag = make('div', 'tag');
    layer.append(over, picked, pins, tag); root.append(layer);
    // What is done in the card is not for the shortcuts nor the menus of the page.
    for (const k of ['pointerdown', 'pointerup', 'mousedown', 'mouseup', 'click', 'dblclick', 'input', 'change', 'paste', 'copy', 'cut', 'focusin', 'focusout']) root.addEventListener(k, e => e.stopPropagation());
    ground = sheet('html, html * { cursor: crosshair !important } iframe { pointer-events: none !important }');
  };
  const dressed = look => {
    for (const [k, v] of Object.entries(look)) layer.style.setProperty('--' + k, v);
    layer.className = still ? 'still' : '';
  };
  /// From the window to the place of the layer, which goes with the page so nothing trembles while it scrolls.
  const origin = () => host.getBoundingClientRect();
  const seat = (box, r, o) => { box.style.display = r.width || r.height ? 'block' : 'none'; box.style.left = r.left - o.left + 'px'; box.style.top = r.top - o.top + 'px'; box.style.width = r.width + 'px'; box.style.height = r.height + 'px' };
  const visible = el => { const r = el.getBoundingClientRect(); return r.width > 0 && r.height > 0 ? r : null };

  let asked = 0;
  const soon = () => { if ((on || seen) && !asked) asked = requestAnimationFrame(() => { asked = 0; draw() }) };
  const draw = () => {
    if (!on && !seen || !host?.isConnected) return;
    const o = origin(), k = 1 / scale, wide = document.documentElement.clientWidth;
    const target = hover?.isConnected && hover !== cur?.el ? hover : null;
    if (target) seat(over, target.getBoundingClientRect(), o); else over.style.display = 'none';
    if (cur?.el.isConnected) seat(picked, cur.el.getBoundingClientRect(), o); else picked.style.display = 'none';
    // The name goes with what is being pointed at: the card already says the other.
    if (target) {
      const r = target.getBoundingClientRect(), size = make('span', '', Math.round(r.width) + ' × ' + Math.round(r.height));
      tag.replaceChildren(label(target), size); tag.style.display = 'block'; tag.style.transform = 'scale(' + k + ')';
      const h = tag.offsetHeight * k, w = tag.offsetWidth * k, top = r.top - h - 6 >= 0 ? r.top - h - 6 : Math.min(r.bottom + 6, innerHeight - h - 4);
      tag.style.left = Math.max(4, Math.min(r.left, wide - w - 4)) - o.left + 'px'; tag.style.top = Math.max(4, top) - o.top + 'px';
    } else tag.style.display = 'none';
    const taken = [];
    for (const pin of pins.children) {
      const el = found.get(pin.mark), r = el && visible(el);
      pin.style.display = r ? 'block' : 'none';
      if (!r) continue;
      let x = Math.min(r.right, wide - 14 * k), y = Math.max(r.top, 14 * k - Math.max(0, scrollY));
      while (taken.some(t => Math.abs(t[0] - x) < 25 * k && Math.abs(t[1] - y) < 20 * k) && x > 40 * k) x -= 27 * k;
      taken.push([x, y]);
      pin.style.transform = 'translate(-50%, -50%) scale(' + k + ')';
      pin.style.left = x - o.left + 'px'; pin.style.top = y - o.top + 'px';
    }
  };
  const pinned = () => {
    if (!root) return;
    pins.replaceChildren(...marks.filter(m => !m.done).map(m => {
      const pin = make('button', m.sent ? 'pin sent' : 'pin', String(m.n));
      pin.mark = m.n; pin.setAttribute('aria-label', words.comment + ' ' + m.n + ': ' + (cut(m.comment, 200) || words.changes));
      // To change it the design mode has to be on, and that is for the window to say.
      pin.addEventListener('click', e => { if (!e.isTrusted) return; hush(); const el = found.get(m.n); if (!on) say('open', ',"n":' + m.n); else if (el) choose(el) });
      for (const k of ['pointerenter', 'focus']) pin.addEventListener(k, e => { if (e.isTrusted) peek(m.n) });
      for (const k of ['pointerleave', 'blur']) pin.addEventListener(k, fade);
      return pin;
    }));
    draw();
    // What is being read follows what is done to it.
    if (note) peek(note.mark, true);
  };

  // MARK: Reading a note

  // It is only there while the pointer is on its sign or on itself.
  let note = null, fading = 0;
  const called = prop => words[{ 'text': 'text', 'color': 'color', 'background-color': 'ground', 'font-size': 'size', 'font-weight': 'weight', 'padding-block': 'padding_y', 'padding-inline': 'padding_x', 'gap': 'gap', 'margin-bottom': 'margin_below', 'border-radius': 'radius', 'text-align': 'align' }[prop]] ?? prop;
  const hush = () => { clearTimeout(fading); note?.parentElement.remove(); note = null };
  const fade = () => { clearTimeout(fading); fading = setTimeout(hush, 200) };
  const peek = (n, again) => {
    clearTimeout(fading);
    if (note?.mark === n && !again) return;
    hush();
    const m = marks.find(m => m.n === n && !m.done), pin = [...pins.children].find(p => p.mark === n);
    if (!m || !pin || pin.style.display === 'none' || cur?.n === n) return;
    const value = v => !v || v === 'transparent' ? words.none : v;
    const chip = v => { if (!/^#[\da-f]{6}$/i.test(v)) return []; const i = make('i'); i.style.background = v; return [i] };
    note = make('div', 'note'); note.mark = n;
    const said = make('div', '', m.comment ? make('p', '', m.comment) : make('div', 'state', words.changes));
    if (m.sent) said.append(make('div', 'state', words.sent));
    note.append(make('div', 'top', said, tool('done', words.resolve, () => say('done', ',"n":' + n)), tool('drop', words.drop, () => say('drop', ',"n":' + n))));
    for (const e of m.edits) {
      const back = tool('back', words.undo, () => say('undo', ',"n":' + n + ',"prop":' + quoted(e.prop))), was = make('s', '', value(e.before)), is = make('ins', '', value(e.after)), name = make('label', '', called(e.prop));
      note.append(e.prop === 'text' ? make('div', 'diff words', name, make('span', '', was, is), back) : make('div', 'diff', name, ...chip(e.before), was, ...chip(e.after), is, back));
    }
    note.addEventListener('pointerenter', () => clearTimeout(fading)); note.addEventListener('pointerleave', fade);
    if (again) note.style.animation = 'none';
    const seat = make('div', 'seat', note); layer.append(seat);
    const k = 1 / scale, o = origin(), at = pin.getBoundingClientRect(), wide = document.documentElement.clientWidth;
    note.style.zoom = k; note.style.maxWidth = Math.min(300, (wide - 16) / k) + 'px';
    const box = seat.getBoundingClientRect(), low = at.bottom + 6 * k, high = at.top - 6 * k - box.height;
    seat.style.left = Math.max(8, Math.min(at.left, wide - box.width - 8)) - o.left + 'px';
    seat.style.top = Math.max(8, low + box.height <= innerHeight - 8 || high < 8 ? low : high) - o.top + 'px';
  };

  // MARK: The card

  const place = () => {
    if (!card || !cur?.el.isConnected) return;
    const k = 1 / scale, o = origin(), r = cur.el.getBoundingClientRect(), wide = document.documentElement.clientWidth, tall = innerHeight, gap = 12, edge = 8;
    card.style.setProperty('--room', (tall - edge * 2) / k + 'px'); card.style.zoom = k;
    for (const area of [cur.said, cur.wordsAt]) if (area) grow(area);
    // Its letters are laid out at the size they are seen: only stretched, they would be too far apart.
    const seat = card.parentElement, box = seat.getBoundingClientRect(), w = box.width, h = box.height, fit = (v, room, size) => Math.max(edge, Math.min(v, room - size - edge));
    let x = fit(r.left, wide, w), y;
    // Under it, over it or at a side; with room nowhere, at the edge of what is seen, where it hides the least.
    if (r.bottom + gap + h <= tall - edge) y = r.bottom + gap;
    else if (r.top - gap - h >= edge) y = r.top - gap - h;
    else {
      y = fit(r.top, tall, h);
      if (r.right + gap + w <= wide - edge) x = r.right + gap; else if (r.left - gap - w >= edge) x = r.left - gap - w; else { x = wide - w - edge; y = tall - h - edge }
    }
    seat.style.left = x - o.left + 'px'; seat.style.top = Math.max(edge, y) - o.top + 'px';
  };
  const grow = area => { area.style.height = 'auto'; area.style.height = Math.min(area.scrollHeight, 140) + 'px' };
  const tool = (name, title, run) => { const b = make('button', 'tool', icon(name)); b.type = 'button'; b.title = title; b.setAttribute('aria-label', title); b.addEventListener('click', e => { if (e.isTrusted) run() }); return b };
  const change = (prop, value) => {
    const was = cur.edits.get(prop), before = was ? was.before : cur.start[prop];
    if (value === before) { cur.edits.delete(prop); const one = live.find(l => l.el === cur.el && l.prop === prop); if (one) { undo(one); live = live.filter(l => l !== one) } }
    else { if (!put(cur.el, prop, value)) return false; cur.edits.set(prop, { before, after: value }) }
    for (const row of card.querySelectorAll('.row')) row.classList.toggle('changed', row.props.some(p => cur.edits.has(p)));
    keep(); soon();
    return true;
  };
  const now = prop => cur.edits.get(prop)?.after ?? cur.start[prop];
  /// A number with its unit: a bare one is in px. The arrows go one by one, and with shift ten by ten.
  const number = (prop, title, side = '') => {
    const f = make('input'), show = v => v.split(' ').map(p => p.replace(/^(-?[\d.]+)px$/, '$1')).join(' ');
    f.type = 'text'; f.spellcheck = false; f.title = title; f.setAttribute('aria-label', title); f.value = show(now(prop));
    const take = () => { const v = f.value.trim().split(/\s+/).map(p => /^-?[\d.]+$/.test(p) ? p + 'px' : p).join(' '); f.classList.toggle('bad', !v || !change(prop, v)) };
    f.addEventListener('input', e => { if (e.isTrusted) take() });
    f.nudge = by => { const n = parseFloat(f.value); if (Number.isNaN(n)) return; f.value = f.value.replace(/^\s*-?[\d.]+/, String(Math.max(prop === 'margin-bottom' ? -9999 : 0, Math.round((n + by) * 100) / 100))); take() };
    const unit = make('em', '', 'px'), fits = () => { unit.hidden = !/^-?[\d.]+$/.test(f.value.trim()) };
    fits(); f.addEventListener('input', fits);
    return make('div', side ? 'value side' : 'value', f, unit, ...(side ? [make('i', '', side)] : []));
  };
  const tinted = (prop, title) => {
    const hex = make('input'), pick = make('input'), chip = make('i');
    hex.type = 'text'; hex.spellcheck = false; pick.type = 'color'; pick.title = hex.title = title; hex.setAttribute('aria-label', title); pick.setAttribute('aria-label', title);
    const wear = v => { const c = colour(v); chip.style.background = c.alpha === 0 ? '' : v; pick.value = c.hex };
    const v = now(prop); hex.value = v === 'transparent' ? '' : v; hex.placeholder = words.none; wear(v);
    pick.addEventListener('input', e => { if (e.isTrusted) { hex.value = pick.value; hex.classList.remove('bad'); wear(pick.value); change(prop, pick.value) } });
    hex.addEventListener('input', e => {
      if (!e.isTrusted) return;
      const typed = hex.value.trim(), v = !typed ? 'transparent' : /^([\da-f]{3}|[\da-f]{6})$/i.test(typed) ? '#' + typed : typed, good = CSS.supports('color', v) && change(prop, v.toLowerCase());
      hex.classList.toggle('bad', !good); if (good) wear(v);
    });
    return make('div', 'tint', hex, pick, chip);
  };
  const row = (title, props, ...inside) => { const r = make('div', 'row', make('label', '', title), make('div', '', ...inside)); r.props = props; r.classList.toggle('changed', props.some(p => cur.edits.has(p))); return r };
  const open = () => {
    card?.parentElement.remove();
    const el = cur.el, w = words, space = spaced(el), wordy = !bare(el);
    const head = make('div', 'head', make('b', '', label(el)));
    if (el.parentElement && el !== document.body) head.append(tool('up', w.parent, parent));
    cur.tools = [tool('done', w.resolve, () => { flush(); say('done', ',"n":' + cur.n); shut() }), tool('drop', w.drop, drop)];
    for (const t of cur.tools) t.hidden = !cur.n;
    head.append(...cur.tools);
    head.append(tool('shut', w.shut, shut));
    const said = make('textarea', 'say'); said.placeholder = w.comment_hint; said.value = cur.comment; said.rows = 1; said.setAttribute('aria-label', w.comment); said.maxLength = 4000;
    said.addEventListener('input', e => { if (e.isTrusted) { cur.comment = said.value; grow(said); keep() } });
    cur.said = said;
    const rows = [];
    if (own(el) || live.some(l => l.el === el && l.prop === 'text')) {
      const text = make('textarea'); text.rows = 1; text.value = now('text'); text.setAttribute('aria-label', w.text); text.maxLength = 2000; cur.wordsAt = text;
      text.addEventListener('input', e => { if (e.isTrusted) { change('text', text.value.replace(/\s+/g, ' ').trim()); grow(text) } });
      rows.push(row(w.text, ['text'], text));
    }
    if (wordy) rows.push(row(w.color, ['color'], tinted('color', w.color)));
    rows.push(row(w.ground, ['background-color'], tinted('background-color', w.ground)));
    if (wordy) {
      const weight = make('select'); weight.title = w.weight; weight.setAttribute('aria-label', w.weight);
      const kinds = ['100', '200', '300', '400', '500', '600', '700', '800', '900'], set = now('font-weight');
      for (const n of kinds.includes(set) ? kinds : [...kinds, set]) { const o = make('option', '', n); o.value = n; weight.append(o) }
      weight.value = set; weight.addEventListener('change', e => { if (e.isTrusted) change('font-weight', weight.value) });
      rows.push(row(w.letter, ['font-size', 'font-weight'], number('font-size', w.size), make('div', 'value', weight, icon('more'))));
    }
    rows.push(row(w.padding, ['padding-block', 'padding-inline'], number('padding-block', w.padding_y, '↕'), number('padding-inline', w.padding_x, '↔')));
    rows.push(row(space === 'gap' ? w.gap : w.margin, [space], number(space, space === 'gap' ? w.gap : w.margin_below, space === 'gap' ? '' : '↓')));
    rows.push(row(w.radius, ['border-radius'], number('border-radius', w.radius)));
    if (wordy) {
      const way = make('div', 'way');
      for (const to of ['left', 'center', 'right', 'justify']) {
        const b = make('button', now('text-align') === to ? 'yes' : '', icon(to)); b.type = 'button'; b.title = w[to]; b.setAttribute('aria-label', w[to]);
        b.addEventListener('click', e => { if (e.isTrusted && change('text-align', to)) for (const o of way.children) o.className = o === b ? 'yes' : '' });
        way.append(b);
      }
      rows.push(row(w.align, ['text-align'], way));
    }
    const send = make('button', 'chat', w.chat); send.type = 'button'; send.title = '⌘ ↵'; send.addEventListener('click', e => { if (e.isTrusted) carry() });
    card = make('div', 'card new', head, said, send, ...rows);
    layer.append(make('div', 'seat', card));
    place();
  };
  /// Chooses an element: the note it already has, or a new one that is only kept once something is said or changed.
  const choose = el => {
    if (cur) leave();
    const mark = marks.find(m => !m.done && found.get(m.n) === el);
    cur = { el, url: location.href, n: mark?.n ?? 0, path: mark?.path ?? path(el), html: markup(el), name: named(el), comment: mark?.comment ?? '', start: {}, edits: new Map((mark?.edits ?? []).map(e => [e.prop, { before: e.before, after: e.after }])) };
    for (const prop of Object.keys(PROPS)) cur.start[prop] = cur.edits.get(prop)?.before ?? read(el, prop);
    hover = at = null; hush(); sizes.observe(el);
    if (!visible(el) || el.getBoundingClientRect().bottom < 0 || el.getBoundingClientRect().top > innerHeight) el.scrollIntoView({ block: 'center', behavior: 'instant' });
    open(); draw();
    cur.said.focus({ preventScroll: true });
  };
  const parent = () => { const up = (cur?.el ?? hover)?.parentElement; if (!up || up === document.documentElement) return; if (cur) choose(up); else { hover = up; at = spot; soon() } };
  const close = () => { if (cur.el !== document.body) sizes.unobserve(cur.el); card?.parentElement.remove(); card = null; cur = null };
  const leave = () => { flush(); close() };
  const shut = () => { if (cur) { leave(); soon() } };
  const drop = () => { clearTimeout(waiting); waiting = 0; say('drop', ',"n":' + cur.n); close(); soon() };

  // MARK: Telling the window

  let waiting = 0;
  const keep = () => { clearTimeout(waiting); waiting = setTimeout(flush, 220) };
  const flush = () => {
    if (!waiting) return;
    clearTimeout(waiting); waiting = 0; report('save');
  };
  const report = kind => {
    const edits = [...cur.edits].map(([p, e]) => '[' + quoted(p) + ',' + quoted(e.before) + ',' + quoted(e.after) + ']').join(',');
    const texts = [['url', cur.url], ['path', cur.path], ['tag', label(cur.el)], ['name', cur.name], ['html', cur.html], ['comment', cur.comment.trim()]].map(([k, v]) => ',' + quoted(k) + ':' + quoted(v)).join('');
    say(kind, ',"s":' + ++seq + ',"wide":' + Math.round(innerWidth) + texts + ',"edits":[' + edits + ']');
  };

  /// It goes to the field of the message, also with nothing said of it: then it is only pointed at.
  const carry = () => { clearTimeout(waiting); waiting = 0; report('chat'); close(); soon() };

  // MARK: Finding them again

  const find = m => {
    const old = found.get(m.n);
    if (old?.isConnected) return old;
    let el = null;
    try { el = document.querySelector(m.path) } catch { /* A selector of another page. */ }
    if (el) found.set(m.n, el); else found.delete(m.n);
    return el;
  };
  let told = null, telling = 0;
  /// Those that are not there. Only after a while: a page that draws itself is not whole at once.
  const tell = () => { clearTimeout(telling); telling = setTimeout(() => { const lost = marks.filter(m => !m.done && !find(m)).map(m => m.n).join(','); if (lost !== told) { told = lost; say('lost', ',"all":' + quoted(lost)) } }, 900) };
  /// The page as the notes say: what was sent is not put again after a load, so the source is seen as it is.
  const settle = () => {
    const wanted = [];
    let missing = false;
    if (cur && !cur.el.isConnected) { let el = null; try { el = document.querySelector(cur.path) } catch { /* It went. */ } if (el) { cur.el = el; sizes.observe(el) } else leave() }
    const mine = cur && (waiting || ack < seq) ? cur.el : null;
    for (const m of marks) {
      const el = find(m);
      if (!el) { missing ||= !m.done; continue }
      if (m.done || el === mine) continue;
      for (const e of m.edits) if (!m.sent || live.some(l => l.el === el && l.prop === e.prop)) { wanted.push([el, e.prop]); put(el, e.prop, e.after) }
    }
    const done = new Set(marks.filter(m => m.done).map(m => found.get(m.n)));
    live = live.filter(l => { if (l.el === mine || wanted.some(w => w[0] === l.el && w[1] === l.prop)) return true; undo(l, done.has(l.el)); return false });
    return missing;
  };
  let tries = 0, again = 0;
  const retry = () => { clearTimeout(again); if (settle() && tries++ < 5) again = setTimeout(retry, 250 * tries); soon() };

  // MARK: The hands

  let spot = null;
  const mine = e => e.target === host;
  const BLOCK = ['pointerdown', 'pointerup', 'mousedown', 'mouseup', 'click', 'dblclick', 'auxclick', 'dragstart', 'touchstart', 'touchend'];
  for (const kind of BLOCK) listen(kind, e => {
    if (!on || mine(e)) return;
    if (e.cancelable) e.preventDefault();
    e.stopImmediatePropagation();
    if (kind !== 'click' || !e.isTrusted) return;
    const el = at && hover?.isConnected ? hover : document.elementFromPoint(e.clientX, e.clientY);
    if (el && el !== host && el !== document.documentElement) choose(el);
  }, { capture: true, passive: false });
  listen('mousemove', e => {
    if (!on) return;
    spot = [e.clientX, e.clientY];
    if (at && at[0] === spot[0] && at[1] === spot[1]) return;
    at = null;
    const el = mine(e) ? null : document.elementFromPoint(e.clientX, e.clientY);
    const next = el && el !== host && el !== document.documentElement ? el : null;
    if (next !== hover) { hover = next; soon() }
  }, true);
  document.addEventListener('mouseleave', () => { if (hover) { hover = null; soon() } });
  listen('keydown', e => {
    if (!on || !e.isTrusted) return;
    const field = mine(e) ? root.activeElement : null;
    // Typed in the card, the letters are not shortcuts of the page. They are written all the same.
    if (field) e.stopImmediatePropagation();
    const take = () => { e.preventDefault(); e.stopImmediatePropagation() };
    if (e.isComposing) return;
    if (e.key === 'Escape') { take(); if (cur) shut(); else say('off') }
    else if (e.key === 'Enter' && (e.metaKey || e.ctrlKey) && cur) { take(); carry() }
    else if (e.key === 'Enter' && field && field.tagName !== 'BUTTON' && !e.shiftKey) { take(); shut() }
    else if (field?.nudge && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) { take(); field.nudge((e.key === 'ArrowUp' ? 1 : -1) * (e.shiftKey ? 10 : 1)) }
    else if (e.key === 'ArrowUp' && (!field || field === cur?.said && !field.value) && (cur || hover)) { take(); parent() }
  }, true);
  for (const kind of ['keyup', 'keypress']) listen(kind, e => { if (on && mine(e)) e.stopImmediatePropagation() }, true);
  listen('scroll', soon, { capture: true, passive: true });
  listen('resize', () => { hush(); soon(); place() });
  for (const kind of ['load', 'transitionend', 'animationend']) listen(kind, soon, true);
  listen('pagehide', () => flush());
  // A page that changes its own address goes somewhere without loading anything.
  let here = location.href;
  const moved = () => { if (location.href !== here) { here = location.href; if (cur) leave(); say('moved') } };
  for (const k of ['pushState', 'replaceState']) { const old = history[k]; history[k] = function (...a) { const r = old.apply(this, a); moved(); return r } }
  for (const kind of ['popstate', 'hashchange']) listen(kind, moved);

  const sizes = new ResizeObserver(soon);
  let changed = 0;
  // Pages that draw themselves put new elements in the place of the old ones.
  const changes = new MutationObserver(() => { if (!changed) changed = setTimeout(() => { changed = 0; settle(); tell(); soon() }, 200) });
  const turn = yes => {
    if (yes === on) return;
    on = yes; hush();
    if (yes) document.adoptedStyleSheets = [...document.adoptedStyleSheets, ground];
    else {
      // What was half written is told first, while it is still heard.
      on = true; if (cur) leave(); on = false;
      hover = at = null;
      document.adoptedStyleSheets = document.adoptedStyleSheets.filter(s => s !== ground);
    }
  };
  /// It is in the page while the mode is on or there are notes to read.
  const stage = yes => {
    if (yes === host.isConnected) return;
    if (yes) {
      document.documentElement.append(host);
      host.style.cssText = 'all: initial !important; position: absolute !important; left: 0 !important; top: 0 !important; width: 0 !important; height: 0 !important; z-index: 2147483647 !important; pointer-events: none !important';
      sizes.observe(document.documentElement); if (document.body) sizes.observe(document.body);
      changes.observe(document.documentElement, { childList: true, subtree: true });
      told = null;
    } else {
      hush(); host.remove();
      sizes.disconnect(); changes.disconnect(); clearTimeout(telling);
    }
  };
  /// All it is told, always whole: whether it is on, how it looks, its words and the notes of this page.
  const tellMe = (word, all) => {
    if (word !== WORD) return;
    build();
    if (all.veil !== undefined) { host.style.setProperty('opacity', all.veil ? '0' : '1', 'important'); return }
    const again = rev !== all.rev, shape = scale !== all.scale;
    ({ words, still, scale, rev, marks, ack } = all);
    dressed(all.look);
    if (all.on) { stage(true); turn(true); seen = false } else { seen = marks.some(m => !m.done); turn(false); stage(seen) }
    tries = 0; retry();
    if ((on || seen) && (again || !pins.childElementCount)) { pinned(); tell() }
    if (cur) {
      const m = marks.find(m => !m.done && (m.n === cur.n || m.path === cur.path));
      if (!waiting && ack >= seq) {
        // Something of it was undone from the window: the card says what there is now.
        const other = m ? m.edits.length !== cur.edits.size || m.edits.some(e => cur.edits.get(e.prop)?.after !== e.after) : cur.n || cur.edits.size;
        cur.n = m?.n ?? 0;
        for (const t of cur.tools) t.hidden = !cur.n;
        if (other) { cur.edits = new Map((m?.edits ?? []).map(e => [e.prop, { before: e.before, after: e.after }])); if (!m) cur.comment = ''; const had = root.activeElement === cur.said; const from = cur.said.selectionStart; open(); card.classList.remove('new'); if (had) { cur.said.focus({ preventScroll: true }); cur.said.setSelectionRange(from, from) } }
      }
    }
    if (shape) { soon(); place() }
    if (all.open) { const m = marks.find(m => m.n === all.open), el = m && find(m); if (el) choose(el) }
  };
  Object.defineProperty(window, '__bruhDesign', { value: tellMe });
})();
