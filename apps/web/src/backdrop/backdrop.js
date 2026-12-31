// What is behind the window of the app, on a page: the same shaders, grain, blur and opening. It follows backdrop.rs layer by
// layer. The sheets are printed once and then only shown; nothing asks for frames at rest.
import { PLACES, THEMES } from './places.js';
export { PLACES, THEMES };

/// How far each sheet goes with the pointer, in points.
const FAR = 4, NEAR = 11;
/// Moments of what is alive in a second, and of the letters, which drift so slowly that half are enough.
const FPS = 24, WEAVING = 12;
const OPENING = 420, FADING = 300, COMES = 180, HAZING = 350;
const OPEN_EASE = 'cubic-bezier(.3,.1,.2,1)', DRIFT = 'cubic-bezier(.15,.75,.3,1)';

const el = (tag, css, inside = []) => { const e = document.createElement(tag); e.style.cssText = css; e.append(...inside); return e; };
const FULL = 'position:absolute;inset:0;';
// Asked for with care: a page is also built where there is no window, and it may only want the lists.
const calm = globalThis.matchMedia?.('(prefers-reduced-motion: reduce)');
const placeOf = id => PLACES.find(p => p.id === id), themeOf = id => THEMES.find(t => t.id === id);

/// The angle and the reach of GPUI's gradient at 150°: its long side takes the whole of it, whatever the shape.
function wash([top, foot], w, h) {
    let x = Math.cos(Math.PI / 3), y = Math.sin(Math.PI / 3);
    if (w > h) y *= h / w; else x *= w / h;
    const half = (Math.abs(x) > Math.abs(y) ? w : h) / 2;
    return `linear-gradient(${Math.atan2(y, x) * 180 / Math.PI + 90}deg,${top} calc(50% - ${half}px),${foot} calc(50% + ${half}px))`;
}
/// The colours of a place without a card that draws it.
const flat = ([paper, , accent, air]) => `radial-gradient(120% 90% at 78% 22%,color-mix(in srgb,${accent} 34%,${air}),transparent 70%),linear-gradient(160deg,${paper},${air} 55%,color-mix(in srgb,${accent} 22%,${air}))`;

/// Puts a background of the app in `host`, as its first child, and keeps it to its size.
///   place     one of PLACES                    theme    one of THEMES, in place of a place
///   picture   the address of an image, in place of both
///   grain, blur  from 0 to 100                 letters  the ones in the corners of a theme
///   reading   there is a page of words over it, so the colours calm down a little
///   presence  how much of a place is seen, from 0.2 to 1 (0.7 in the app)
///   dim       how much of its own colour goes over a picture, from 0 to 0.85
///   middle    where the words are, in points from the left; the centre when it is not said
///   motion    what is alive in a scene moves
/// `set` takes any of them, and `from: {x, y}`, in points of the host, from where a new background opens. Without it, it opens from the
/// pointer if it is over the host, or from the centre. It answers when what was asked is in sight.
export function backdrop(host, options = {}) {
    let now = { place: 'meadow', theme: null, picture: null, dark: false, grain: 50, blur: 20, letters: true, reading: false, presence: 0.7, dim: 0, middle: null, motion: true, ...options };
    const stack = el('div', FULL), veil = el('div', FULL + 'opacity:0'), grain = el('div', FULL + 'opacity:0;background-size:256px 256px;image-rendering:pixelated');
    const root = el('div', FULL + 'overflow:hidden;pointer-events:none;contain:strict', [stack, veil, grain]);
    root.setAttribute('aria-hidden', 'true');
    host.prepend(root);
    let w = host.clientWidth, h = host.clientHeight, layers = [], woven = null, seen = false, shown = false, gone = false, asked = 0, pointer = null, aim = [0, 0], beating = false, due = 0;
    const last = () => layers.at(-1);

    // MARK: Where each thing goes

    const room = () => [w + press.SPARE * 2, h + press.SPARE * 2];
    const sheet = () => { const [rw, rh] = room(), tall = Math.max(rh, rw / press.RATIO); return [tall * press.RATIO, tall]; };
    const shifted = layer => layer.place ? sheet()[0] * press.shift(layer.place, room()[0] / sheet()[0]) : 0;
    /// Placed as `placed` does: in the middle, moved by the pointer as far as it reaches.
    function lay(e, size, reach, moved = 0) {
        e.style.cssText = `position:absolute;max-width:none;left:${w / 2 - moved - size[0] / 2}px;top:${h / 2 - size[1] / 2}px;width:${size[0]}px;height:${size[1]}px;object-fit:cover;transform:translate(${-aim[0] * reach}px,${-aim[1] * reach * 0.6}px);transition:transform ${aim[0] || aim[1] ? 0.6 : 0.9}s ${DRIFT}`;
        e.reach = reach;
    }
    function arrange(layer) {
        if (layer.wash) layer.root.style.background = wash(layer.wash, w, h);
        if (!layer.near && !layer.far) return;
        const moved = shifted(layer), of = layer.place ? sheet() : room();
        if (layer.far) lay(layer.far, of, FAR, moved);
        if (layer.near) lay(layer.near, of, NEAR, moved);
        if (layer.life) lay(layer.life, room(), NEAR);
        soften(layer);
    }
    /// Cuts what is out of focus for the window as it is now.
    function soften(layer) {
        if (!layer.mist || !paper) return;
        const amount = Math.min(100, Math.max(0, Math.round(now.blur)));
        if (!amount) { if (layer.haze) { const e = layer.haze; layer.haze = null; fade(e, 0, 250, 'ease-in-out').then(() => e.remove()); } return; }
        const fresh = !layer.haze;
        layer.haze ??= el('canvas', '');
        paper.haze(layer.haze, layer.mist, { inside: [w, h], middle: now.middle > 0 && now.middle < w ? now.middle : w / 2, sheet: layer.place ? sheet() : room(), moved: shifted(layer), spare: press.SPARE, amount });
        lay(layer.haze, room(), NEAR);
        if (fresh) { layer.sheets.append(layer.haze); if (layer.open) fade(layer.haze, 1, HAZING, 'ease-in-out', 0); else layer.haze.style.opacity = 0; }
        else if (!layer.open) layer.haze.style.opacity = 0;
    }
    function fade(e, to, ms, easing, from) {
        const start = from ?? getComputedStyle(e).opacity;
        e.style.opacity = to;
        return calm.matches || document.hidden ? Promise.resolve() : e.animate([{ opacity: start }, { opacity: to }], { duration: ms, easing }).finished.catch(() => {});
    }

    // MARK: Changes

    let press, paper;
    const key = () => now.picture ? 'picture:' + now.picture : now.theme ? 'theme:' + now.theme : 'place:' + now.place;
    /// What stands alone with nothing to print it with.
    async function make(id) {
        const [kind] = id.split(':', 1), name = id.slice(kind.length + 1), { dark } = now, light = dark ? 'dark' : 'light';
        const layer = { id, dark, place: null, root: el('div', FULL), sheets: el('div', FULL), open: false };
        layer.root.append(layer.sheets);
        [press, paper] = await Promise.all([import('./press.js'), import('./paper.js')]);
        if (kind === 'theme') { layer.wash = themeOf(name)[light].wash; layer.open = true; return layer; }
        try {
            if (kind === 'place') {
                layer.place = name; layer.ground = placeOf(name)[light][3]; layer.height = press.height(sheet()[1] * devicePixelRatio);
                Object.assign(layer, await press.stills(name, dark, layer.height));
            } else {
                const { soften } = await import('./picture.js');
                layer.ground = dark ? '#1e1e1e' : '#f5f5f5'; layer.shape = Math.round(w / h * 10);
                Object.assign(layer, await soften(name, dark, w, h));
            }
        } catch (why) {
            // Without a card, its colours; without the picture, the plain panel. What is seen is never a hole.
            console.info('backdrop:', why.message);
            layer.sheets.style.background = kind === 'place' ? flat(placeOf(name)[light]) : ''; layer.place = null;
        }
        layer.sheets.append(...[layer.far, layer.near].filter(Boolean));
        return layer;
    }
    /// Looks at what should be there, and begins the change if it is another.
    async function follow(from) {
        if (gone || !seen || !w || !h) return;
        const id = key(), turn = ++asked, top = last();
        if (top && top.id === id && top.dark === now.dark) { cover(); layers.forEach(soften); breathe(); return; }
        // Without the pieces to make it (the net went away), what was there stays.
        const layer = await make(id).catch(why => { console.info('backdrop:', why.message); });
        if (!layer) return;
        // While it was printed something else could be asked: that one goes in its place.
        if (gone || turn !== asked) return;
        const before = last();
        // The size may be another one by now.
        arrange(layer);
        // Words change their ink at once: a day is never opened over a night.
        const reset = !before || before.dark !== layer.dark;
        still(before);
        layers.push(layer); stack.append(layer.root);
        cover();
        if (reset) {
            // Over what the page has there it comes in softly; over another light, on its own ground.
            if (before) { layer.root.style.background ||= layer.ground; drop(layer); }
            open(layer);
            await fade(layer.sheets, 1, COMES, 'ease-out', 0);
            if (!layer.wash) layer.root.style.background = layer.ground;
        } else {
            if (!layer.wash) layer.root.style.background = layer.ground;
            // A picture fades, as in the app: only what the shader or a gradient draws opens as light.
            if (calm.matches || document.hidden || !shown) layer.root.style.opacity = 1; else if (id.startsWith('picture:')) await fade(layer.root, 1, FADING, 'ease-out', 0); else await reveal(layer, from);
            if (gone || !layers.includes(layer)) return;
            open(layer); drop(layer);
        }
    }
    /// It is whole: what is out of focus comes in and what is alive begins.
    function open(layer) {
        if (!layer.open || layer.wash) { layer.open = true; if (layer.haze) fade(layer.haze, 1, HAZING, 'ease-in-out', 0); }
        breathe();
    }
    /// Lets go of what is under a layer that covers it all.
    function drop(layer) { const at = layers.indexOf(layer); for (const l of layers.splice(0, at)) { still(l); l.root.remove(); } }
    /// Like light from a point: a circle with a soft edge that ends a third past the farthest corner.
    function reveal(layer, from) {
        const at = from ?? pointer ?? { x: w / 2, y: h / 2 }, reach = 1.3 * Math.max(...[[0, 0], [w, 0], [0, h], [w, h]].map(([x, y]) => Math.hypot(at.x - x, at.y - y)));
        // Its clock is an animation of nothing: the browser does the easing, and stops it with the page.
        const clock = layer.root.animate(null, { duration: OPENING, easing: OPEN_EASE });
        return new Promise(done => {
            const step = () => {
                const e = clock.playState === 'finished' || gone || !shown || document.hidden || calm.matches || layer !== last() ? 1 : clock.effect.getComputedTiming().progress ?? 0;
                const mask = e >= 1 ? '' : `radial-gradient(circle at ${at.x}px ${at.y}px,#000 ${0.8 * e * reach}px,transparent ${(0.06 + 0.94 * e) * reach}px)`;
                layer.root.style.webkitMaskImage = mask; layer.root.style.maskImage = mask;
                if (e >= 1) done(); else requestAnimationFrame(step);
            };
            step();
        });
    }
    /// The veil, the paper and the letters, which are of the whole window.
    function cover() {
        const layer = last(); if (!layer) return;
        const place = layer.place && placeOf(layer.place), alone = !place && layer.id.startsWith('place:');
        // How much of its air goes over a scene, and a little more under a page of words.
        const much = place ? (1 - Math.min(1, Math.max(0.2, now.presence))) ** 1.3 * 0.9 : 0, focus = now.reading ? place?.gradient ? 0.06 : 0.13 : 0;
        veil.style.transition = calm.matches ? '' : 'opacity .28s ease-in-out';
        if (place) { veil.style.background = layer.ground; veil.style.opacity = much + (1 - much) * focus; }
        else if (layer.air) { veil.style.background = `rgb(${layer.air})`; veil.style.opacity = Math.min(1, now.dim * (layer.dark ? 1.05 : 1.08)); }
        else veil.style.opacity = 0;
        // With no shapes under it the same grain is seen much more. The plain panel and a picture have none.
        const strength = (place || alone ? 1 : layer.wash && layer.id !== 'theme:natural' ? 0.4 : 0) * Math.min(100, Math.max(0, now.grain)) / 100;
        grain.style.opacity = strength;
        if (strength) paper.paper(layer.dark).then(tile => { if (last() === layer) grain.style.backgroundImage = tile; });
        const fits = now.letters && layer.wash;
        if (!fits && woven) { woven.canvas.remove(); woven = null; }
        if (fits) {
            const theme = themeOf(layer.id.slice(6)), ink = theme.id === 'natural' ? layer.dark ? '#c8c8ce' : '#55555c' : theme[layer.dark ? 'dark' : 'light'].accent;
            if (!woven) { woven = { canvas: el('canvas', FULL + 'width:100%;height:100%'), time: 0 }; const mine = woven; import('./letters.js').then(m => { mine.weave = m.weave; if (woven === mine) { knit(); breathe(); fade(mine.canvas, 1, 700, 'ease-out', 0); } }); root.append(woven.canvas); }
            Object.assign(woven, { ink, strength: layer.dark ? 0.26 : 0.23 });
            knit();
        }
    }
    const knit = () => woven?.weave?.(woven.canvas, w, h, woven.ink, woven.strength, woven.time);

    // MARK: Life

    /// Only while somebody could see it: in the window, in a tab that is looked at, and if movement is welcome.
    const watched = () => !gone && shown && !document.hidden && !calm.matches;
    function breathe() {
        const layer = last(), scene = layer?.place && layer.open && !placeOf(layer.place).gradient;
        // Who turns movement off gets the still picture back; out of sight it keeps its last moment.
        if (scene && layer.life && (!now.motion || calm.matches)) still(layer);
        if (beating || !now.motion || !watched() || !(woven?.weave || scene)) return;
        beating = true;
        // The beat is kept from one moment to the next, so that waiting for the screen does not slow it.
        const step = 1000 / (scene ? FPS : WEAVING), began = performance.now();
        due = Math.max(began, due + step);
        setTimeout(() => requestAnimationFrame(async () => {
            const passed = Math.min(0.15, (performance.now() - began) / 1000);
            let goes = true;
            if (watched() && last() === layer) { if (woven) { woven.time += passed; knit(); } else if (scene && now.motion) goes = await live(layer, passed); }
            beating = false;
            if (goes) breathe();
        }), due - began);
    }
    async function live(layer, passed) {
        try {
            layer.draw ??= await press.living(layer.place);
            const [rw, rh] = room(), tall = Math.max(rh, rw / press.RATIO), most = Math.min(1, 2560 / rw), crop = [rw / (tall * press.RATIO), rh / tall];
            layer.time = (layer.time ?? press.START) + passed;
            const canvas = layer.life ?? el('canvas', '');
            layer.draw(canvas, { size: [Math.round(rw * most), Math.round(rh * most)], dark: layer.dark, front: true, time: layer.time, crop, shift: press.shift(layer.place, crop[0]) });
            if (!layer.life) { layer.life = canvas; lay(canvas, [rw, rh], NEAR); (layer.near ?? layer.far).after(canvas); }
            return true;
        } catch (why) { console.info('backdrop:', why.message); return false; }
    }
    function still(layer) { if (layer?.life) { layer.life.remove(); layer.life = null; } }

    // MARK: The window it is in

    let resized = 0;
    const sizes = new ResizeObserver(() => {
        const first = !w || !h;
        w = host.clientWidth; h = host.clientHeight;
        if (!w || !h) return;
        layers.forEach(arrange); knit();
        if (first) return void follow();
        // Printed again only when it needs another size, and once it stops changing.
        clearTimeout(resized);
        resized = setTimeout(async () => {
            const layer = last();
            if (!layer?.open || gone) return;
            const other = layer.place ? press.height(sheet()[1] * devicePixelRatio) !== layer.height : layer.shape && layer.shape !== Math.round(w / h * 10);
            if (!other) return;
            const again = await make(layer.id).catch(() => null);
            if (!again?.near && !again?.far || last() !== layer || layer.dark !== again.dark) return;
            for (const part of ['far', 'near']) if (layer[part] && again[part]) { layer[part].replaceWith(again[part]); layer[part] = again[part]; }
            Object.assign(layer, { mist: again.mist, height: again.height, shape: again.shape });
            arrange(layer);
        }, 160);
    });
    sizes.observe(host);
    const sights = new IntersectionObserver(([e]) => { const before = seen; seen = e.isIntersecting; if (seen && !before) follow().then(finish); }, { rootMargin: '200px' });
    sights.observe(host);
    // It is printed a little before it is seen, and it lives only while it is.
    const near = new IntersectionObserver(([e]) => { shown = e.isIntersecting; breathe(); });
    near.observe(host);
    let when = 0;
    function lean(to) {
        if (to[0] === aim[0] && to[1] === aim[1]) return;
        aim = to;
        for (const layer of layers) for (const e of [layer.far, layer.near, layer.life, layer.haze]) if (e) { e.style.transitionDuration = to[0] || to[1] ? '.6s' : '.9s'; e.style.transform = `translate(${-to[0] * e.reach}px,${-to[1] * e.reach * 0.6}px)`; }
    }
    function moved(e) {
        if (!seen || e.pointerType === 'touch' || performance.now() - when < 50) return;
        when = performance.now();
        const b = host.getBoundingClientRect(), x = e.clientX - b.left, y = e.clientY - b.top;
        pointer = x >= 0 && y >= 0 && x <= w && y <= h ? { x, y } : null;
        const to = pointer && !calm.matches ? [x / w * 2 - 1, y / h * 2 - 1] : [0, 0];
        if (!pointer || Math.hypot(to[0] - aim[0], to[1] - aim[1]) > 0.03) lean(to);
    }
    const left = () => { pointer = null; lean([0, 0]); }, back = () => breathe();
    addEventListener('pointermove', moved, { passive: true });
    document.documentElement.addEventListener('pointerleave', left);
    document.addEventListener('visibilitychange', back);
    calm.addEventListener('change', back);

    let waiting = [];
    const finish = () => { const all = waiting; waiting = []; for (const done of all) done(); };
    return {
        set({ from, ...change } = {}) {
            // One of the three: the last one said is the one that is seen.
            if (change.place && !placeOf(change.place)) delete change.place;
            if (change.theme && !themeOf(change.theme)) delete change.theme;
            if (change.picture) change = { theme: null, ...change }; else if (change.theme) change = { ...change, picture: null }; else if (change.place) change = { ...change, theme: null, picture: null };
            now = { ...now, ...change };
            // Out of sight it is only noted down: it will be printed when it comes near.
            return seen ? follow(from) : new Promise(done => waiting.push(done));
        },
        thumb: (place, dark, width, height) => import('./press.js').then(m => m.thumb(place, dark, width, height)),
        destroy() {
            gone = true; clearTimeout(resized); sizes.disconnect(); sights.disconnect(); near.disconnect(); finish();
            removeEventListener('pointermove', moved); document.documentElement.removeEventListener('pointerleave', left);
            document.removeEventListener('visibilitychange', back); calm.removeEventListener('change', back);
            root.remove(); layers = [];
        },
    };
}
