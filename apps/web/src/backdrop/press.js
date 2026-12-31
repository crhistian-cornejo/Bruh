// Prints the places with WebGL2, out of sight, as press.rs does with wgpu. There is one press for every backdrop of the page:
// it prints on its own sheet and whoever asked copies it to theirs.
import { PLACES } from './places.js';

/// The moment at which what is alive begins, and the one of the still pictures.
export const START = 40;
/// The shape of a printed sheet.
export const RATIO = 1.6;
/// What is left over around a frame, in points, for the sheets to move.
export const SPARE = 14;
/// The part of a sheet that a frame of these points shows.
export const seen = (w, h) => { const tall = Math.max(h + 2 * SPARE, (w + 2 * SPARE) / RATIO); return [w / (tall * RATIO), h / tall]; };
/// The heights it prints at.
export const height = needed => [160, 320, 640, 960, 1280].find(h => h >= needed * 0.9) ?? 1280;
/// Keep the tree and the tower at four fifths of the frame, even on a narrow one.
export const shift = (place, width) => ['christmas-eve', 'lighthouse', 'jacaranda'].includes(place) ? (1 - width) * 0.30 : 0;

/// What the shader is told: the same fields as `Look` in WGSL. The first line of `main` counts from the top, as Metal does.
const TOLD = `#version 300 es
precision highp float;precision highp int;
uniform vec2 u_size,u_crop;uniform uint u_kind,u_dark,u_front,u_straight,u_calm,u_haze;uniform float u_time,u_shift,u_high;
vec2 pixel;out vec4 ink;
`;
const FRAME = 'pixel=vec2(gl_FragCoord.x,u_high-gl_FragCoord.y);vec2 uv=vec2(.5+u_shift,.5)+(pixel/u_size-.5)*u_crop;float px=.75*u_crop.y/u_size.y;bool dark=u_dark!=0u;';
const STILL = call => `void main(){${FRAME}bool front=u_front!=0u;vec2 p=vec2(uv.x*u_size.x/u_size.y*u_crop.y/u_crop.x,uv.y);vec4 c=${call};float tone=dot(c.rgb,vec3(.2126,.7152,.0722))/max(c.a,.001);ink=printed(c,dark,grit()*grain_of(dark,tone));}`;
const ALIVE = call => `void main(){${FRAME}vec2 p=vec2(uv.x*1.6,uv.y);ink=printed(${call},dark,0.);}`;

/// Only what a main needs, each one after those it calls: a program for one place is ready much sooner than one for all.
function gather(main, parts) {
    const done = new Set(), out = [];
    const add = text => { for (const [word] of text.matchAll(/[A-Za-z_]\w*/g)) if (Object.hasOwn(parts, word) && !done.has(word)) { done.add(word); add(parts[word]); out.push(parts[word]); } };
    add(main);
    return TOLD + out.join('\n') + '\n' + main;
}

let press;
class Press {
    programs = new Map();
    constructor() {
        this.canvas = document.createElement('canvas');
        const gl = this.gl = this.canvas.getContext('webgl2', { antialias: false, depth: false, premultipliedAlpha: true, powerPreference: 'low-power' });
        if (!gl) throw Error('no WebGL2');
        this.parallel = gl.getExtension('KHR_parallel_shader_compile');
        this.most = Math.min(gl.getParameter(gl.MAX_TEXTURE_SIZE), ...gl.getParameter(gl.MAX_VIEWPORT_DIMS));
        // The card can go away: whoever asks next gets a new press.
        this.canvas.addEventListener('webglcontextlost', () => { if (press === this) press = undefined; });
    }
    /// The program of a place, at rest or alive. It is prepared without holding the page where the browser can do that.
    program(place, alive) {
        const key = place + alive;
        if (!this.programs.has(key)) {
            const made = this.prepare(place, alive);
            made.catch(() => this.programs.delete(key));
            this.programs.set(key, made);
        }
        return this.programs.get(key);
    }
    async prepare(place, alive) {
        const { gl } = this, kind = PLACES.findIndex(p => p.id === place), scene = !PLACES[kind].gradient;
        const [grain, scenes, life] = await Promise.all([import('./glsl-grain.js'), scene && import('./glsl-scenes.js'), alive && import('./glsl-life.js')]);
        const name = grain.SCENES[kind], call = scene ? `${name}(p,dark,front,px)` : name === 'meadow' ? 'meadow(p,dark,front)' : `vec4(${name}(p,dark),1.)`;
        const source = gather(alive ? ALIVE(`alive${kind}(u_kind,p,u_time,dark,px)`) : STILL(call), { ...grain.default, ...scenes?.default, ...life?.default });
        const program = gl.createProgram(), shaders = [[gl.VERTEX_SHADER, '#version 300 es\nvoid main(){gl_Position=vec4(vec2((gl_VertexID<<1)&2,gl_VertexID&2)*2.-1.,0.,1.);}'], [gl.FRAGMENT_SHADER, source]].map(([type, text]) => {
            const s = gl.createShader(type); gl.shaderSource(s, text); gl.compileShader(s); gl.attachShader(program, s); return s;
        });
        gl.linkProgram(program);
        while (this.parallel && !gl.isContextLost() && !gl.getProgramParameter(program, this.parallel.COMPLETION_STATUS_KHR)) await new Promise(r => setTimeout(r, 8));
        if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw Error(`${place}: ${gl.getShaderInfoLog(shaders[1]) || 'the card went away'}`);
        for (const s of shaders) gl.deleteShader(s);
        const at = Object.fromEntries(Array.from({ length: gl.getProgramParameter(program, gl.ACTIVE_UNIFORMS) }, (_, i) => gl.getActiveUniform(program, i).name).map(n => [n.slice(2), gl.getUniformLocation(program, n)]));
        return { program, at, kind };
    }
    /// Draws at the top left of its sheet. `over` leaves what was there under it.
    draw({ program, at, kind }, { size: [w, h], dark, front = false, time = START, crop = [1, 1], shift = 0, calm = true, over = false }) {
        const { gl, canvas } = this;
        // With nothing to print for a while the sheet is let go.
        clearTimeout(this.rest); this.rest = setTimeout(() => { canvas.width = canvas.height = 1; }, 3000);
        // One sheet serves for all: it grows with what is asked, and does not stay big for something small.
        if (!over && (canvas.width < w || canvas.height < h || canvas.width * canvas.height > 4 * w * h)) { canvas.width = w; canvas.height = h; }
        gl.viewport(0, canvas.height - h, w, h);
        if (!over) { gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT); }
        if (over) gl.enable(gl.BLEND); else gl.disable(gl.BLEND);
        gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
        gl.useProgram(program);
        gl.uniform2f(at.size, w, h); gl.uniform2f(at.crop, ...crop);
        gl.uniform1ui(at.kind, kind); gl.uniform1ui(at.dark, +dark); gl.uniform1ui(at.front, +front); gl.uniform1ui(at.calm, calm ? 2 : 0);
        gl.uniform1f(at.time, time); gl.uniform1f(at.shift, shift); gl.uniform1f(at.high, canvas.height);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
    }
    /// Copies what was just drawn. It has to be in the same go: the sheet is not kept.
    copy(to, [w, h]) { if (to.width !== w || to.height !== h) { to.width = w; to.height = h; } else to.getContext('2d').clearRect(0, 0, w, h); to.getContext('2d').drawImage(this.canvas, 0, 0, w, h, 0, 0, w, h); return to; }
}
const machine = () => press ??= new Press();
const page = () => document.createElement('canvas');
/// A gradient has nothing near, but for the flowers of the meadow.
const near = place => place === 'meadow' || !PLACES.find(p => p.id === place).gradient;

/// The far sheet, the near one if there is something in it, and all of it small, for what is out of focus.
export async function stills(place, dark, tall) {
    const p = machine(), program = await p.program(place, false), size = [Math.round(tall * RATIO), tall].map(v => Math.min(v, p.most)), small = [256, 160];
    const print = front => { p.draw(program, { size, dark, front }); return p.copy(page(), size); };
    const far = print(false), close = near(place) ? print(true) : null;
    p.draw(program, { size: small, dark });
    if (close) p.draw(program, { size: small, dark, front: true, over: true });
    const mist = page(); mist.width = 256; mist.height = 160;
    const pen = mist.getContext('2d', { willReadFrequently: true });
    pen.drawImage(p.canvas, 0, 0, 256, 160, 0, 0, 256, 160);
    return { far, near: close, mist: pen.getImageData(0, 0, 256, 160) };
}
/// What prints the moments of a place in a canvas of its own.
export async function living(place) {
    const p = machine(), program = await p.program(place, true);
    return (to, look) => { if (p.gl.isContextLost()) throw Error('the card went away'); p.draw(program, look); p.copy(to, look.size); };
}
/// The small picture of a place, as in the settings of the app: with its grain in it and stronger than behind words.
let line = Promise.resolve();
export function thumb(place, dark, w, h) {
    const made = line.then(async () => {
        const p = machine(), program = await p.program(place, false), scale = Math.min(devicePixelRatio || 1, 2), crop = seen(w, h);
        const look = { size: [Math.round(w * scale), Math.round(h * scale)], dark, crop, shift: shift(place, crop[0]), calm: false };
        p.draw(program, look);
        if (near(place)) p.draw(program, { ...look, front: true, over: true });
        const card = p.copy(page(), look.size);
        card.style.cssText = `width:${w}px;height:${h}px`;
        return card;
    });
    // They go one by one, and the page breathes between them.
    line = made.catch(() => {}).then(() => new Promise(r => setTimeout(r)));
    return made;
}
