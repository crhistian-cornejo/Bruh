// Lives in every page, before anything of the page runs. It numbers what can be touched, keeps what the console says and moves the
// page for the tools of the models.
(() => {
  if (window.__bruh) return;
  const log = [], marks = new Map(); let count = 0;
  const keep = (kind, all) => { log.push(kind + ': ' + all.map(v => { try { return typeof v === 'string' ? v : v instanceof Error ? v.stack || v.message : JSON.stringify(v) } catch { return String(v) } }).join(' ').slice(0, 600)); if (log.length > 200) log.shift() };
  for (const k of ['log', 'info', 'warn', 'error']) { const old = console[k]; console[k] = (...a) => { keep(k, a); old.apply(console, a) } }
  addEventListener('error', e => keep('error', [e.message + ' (' + (e.filename || '') + ':' + (e.lineno || 0) + ')']));
  addEventListener('unhandledrejection', e => keep('error', [e.reason]));
  const seen = e => { const r = e.getBoundingClientRect(), s = getComputedStyle(e); return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && s.display !== 'none' };
  const name = e => (e.getAttribute('aria-label') || e.labels?.[0]?.innerText || e.innerText || e.placeholder || e.title || e.alt || e.name || '').trim().replace(/\s+/g, ' ').slice(0, 120);
  // What is a password, or ever was: its value is never told, whatever the page turns the field into.
  const hidden = new WeakSet();
  const secret = e => { if (e.type === 'password' || /password/i.test(e.getAttribute?.('autocomplete') || '')) hidden.add(e); return hidden.has(e) };
  const turned = all => { for (const m of all) if (m.oldValue?.toLowerCase() === 'password') hidden.add(m.target) };
  const watch = new MutationObserver(turned);
  watch.observe(document, { subtree: true, attributes: true, attributeFilter: ['type'], attributeOldValue: true });
  // One typed in counts too, though nothing has read it yet.
  for (const t of ['focus', 'input']) addEventListener(t, e => { if (e.target instanceof HTMLInputElement) secret(e.target) }, true);
  const mark = e => { for (const [k, v] of marks) if (v === e) return k; const k = 'e' + (++count); marks.set(k, e); return k };
  const touch = 'a[href],button,input,textarea,select,summary,[role=button],[role=link],[role=tab],[role=checkbox],[role=menuitem],[contenteditable=true],[onclick]';
  const read = () => {
    const out = ['Página: ' + document.title, 'Dirección: ' + location.href], walk = document.createTreeWalker(document.body, NodeFilter.SHOW_ELEMENT); let size = 0;
    turned(watch.takeRecords());
    for (let e = walk.nextNode(); e && size < 14000; e = walk.nextNode()) {
      if (['SCRIPT', 'STYLE', 'NOSCRIPT', 'SVG'].includes(e.tagName.toUpperCase()) || !seen(e)) continue;
      let line = '';
      if (e.matches(touch)) { const kept = secret(e); line = '[' + mark(e) + '] ' + (e.getAttribute('role') || e.tagName.toLowerCase()) + (e.type ? ' ' + e.type : '') + ' «' + name(e) + '»' + ('value' in e && !kept && e.value ? ' = ' + String(e.value).slice(0, 120) : '') + (e.checked ? ' (marcado)' : '') + (e.disabled ? ' (desactivado)' : '') }
      else { const own = [...e.childNodes].filter(n => n.nodeType === 3).map(n => n.textContent.trim()).filter(Boolean).join(' '); if (own && !e.closest(touch)) line = (/^H[1-6]$/.test(e.tagName) ? '#'.repeat(+e.tagName[1]) + ' ' : '') + own.slice(0, 400) }
      if (line) { out.push(line); size += line.length }
    }
    const bad = log.filter(l => l.startsWith('error')).length; if (bad) out.push('(' + bad + ' errores en la consola)');
    return out.join('\n');
  };
  const find = k => { const e = marks.get(k); if (!e || !e.isConnected) throw 'Esa referencia ya no está: vuelve a leer la página.'; e.scrollIntoView({ block: 'center', behavior: 'instant' }); return e };
  // Only what this computer serves is for the models, and the origin of outside whose login was lent. It is asked here too: the
  // page may have changed between the question and this.
  const home = lent => {
    if (location.href === 'about:blank') throw 'La página no cargó. ¿Está arrancado el servidor?';
    if (lent && location.protocol === 'https:' && location.origin === lent) return true;
    const host = location.hostname.toLowerCase();
    if (!/^https?:$/.test(location.protocol) || !(host === 'localhost' || host.endsWith('.localhost') || host === '127.0.0.1' || host === '[::1]')) throw 'Esa página no es de este equipo: solo la ve el usuario.';
    return true;
  };
  // What scrolls: the page, or the part of it that has the middle of the window.
  const scroller = () => {
    const whole = document.scrollingElement || document.documentElement;
    if (whole.scrollHeight > whole.clientHeight + 4) return whole;
    for (let e = document.elementFromPoint(innerWidth / 2, innerHeight / 2); e; e = e.parentElement) if (e.scrollHeight > e.clientHeight + 4 && /auto|scroll/.test(getComputedStyle(e).overflowY)) return e;
    return whole;
  };
  const scroll = (to, k) => {
    if (k) find(k); else scroller().scrollBy({ top: (to === 'up' ? -0.85 : 0.85) * innerHeight, behavior: 'instant' });
    const s = scroller(), top = Math.round(s.scrollTop), end = Math.round(s.scrollTop + s.clientHeight);
    return 'Se ve de ' + top + ' a ' + end + ' px, de ' + s.scrollHeight + ' px de alto.' + (end >= s.scrollHeight - 2 ? ' Es el final de la página.' : top <= 1 ? ' Es el principio de la página.' : '');
  };
  // Written as a person would, so that the frameworks of the page take it.
  const put = (e, text) => { e.focus(); if (e.isContentEditable) e.textContent = text; else { const p = e instanceof HTMLTextAreaElement ? HTMLTextAreaElement : e instanceof HTMLSelectElement ? HTMLSelectElement : HTMLInputElement; Object.getOwnPropertyDescriptor(p.prototype, 'value').set.call(e, text) } e.dispatchEvent(new InputEvent('input', { bubbles: true, data: text })); e.dispatchEvent(new Event('change', { bubbles: true })) };
  const enter = e => { for (const t of ['keydown', 'keyup']) e.dispatchEvent(new KeyboardEvent(t, { key: 'Enter', code: 'Enter', keyCode: 13, bubbles: true })) };
  // Writes a login in the form in sight. The password comes from Bruh and nothing of it goes back.
  const fill = (origin, user, pass, send) => {
    if (location.origin !== origin) throw 'La página cambió de sitio: no escribí nada.';
    const open = [...document.querySelectorAll('input')].filter(e => seen(e) && !e.disabled && !e.readOnly);
    const asks = open.filter(e => e.type === 'password' && e.autocomplete !== 'new-password'), now = asks.find(e => e.autocomplete === 'current-password');
    if (!now && (asks.length > 1 || !asks.length && open.some(e => e.type === 'password'))) throw 'Ese formulario es para registrarse o cambiar la contraseña: no escribo ahí la guardada.';
    const box = now || asks[0];
    const words = open.filter(e => /^(text|email|tel)$/.test(e.type) && (!box || e.form === box.form));
    const named = words.find(e => /username|email/.test(e.autocomplete));
    const who = box ? named || words.filter(e => e.compareDocumentPosition(box) & Node.DOCUMENT_POSITION_FOLLOWING).pop() : named || words.find(e => e.type === 'email');
    if (!box && !(who && user)) throw 'No veo en la página un formulario para entrar.';
    if (who && user) put(who, user);
    // Dots even if the page turns it into plain text: it is not there to be read.
    if (box) { hidden.add(box); box.style.setProperty('-webkit-text-security', 'disc', 'important'); put(box, pass) }
    if (send) { const last = box || who, form = last.form, button = form?.querySelector('button[type=submit],input[type=submit],button:not([type])'); if (button) button.click(); else { enter(last); form?.requestSubmit() } }
    return !box ? 'user' : send ? 'sent' : 'filled';
  };
  // A page out of sight is asleep: what enters with an animation stays at its first frame, often invisible. It is taken to its end;
  // what goes round for ever has none.
  const settle = () => { if (document.hidden) for (const a of document.getAnimations()) if (a.playState === 'running' && Number.isFinite(a.effect?.getComputedTiming().endTime)) a.finish(); return 'ok' };
  let cover = null;
  const mask = on => { cover?.remove(); cover = null; if (on) { cover = document.createElement('style'); cover.textContent = 'input,textarea{-webkit-text-security:disc!important}'; document.documentElement.appendChild(cover) } return 'ok' };
  const all = {
    home, scroll, fill, mask, settle, size: () => innerWidth + ' × ' + innerHeight,
    read, console: () => log.slice(-80).join('\n') || 'La consola está vacía.',
    click: k => { find(k).click(); return 'ok' },
    type: (k, text, submit) => { const e = find(k); if (secret(e)) throw 'Las contraseñas las escribe el usuario, o Bruh con web_login.'; put(e, text); if (submit) { enter(e); e.form?.requestSubmit() } return 'ok' },
  };
  // The page cannot put another in its place.
  Object.defineProperty(window, '__bruh', { value: Object.freeze(all) });
})();
