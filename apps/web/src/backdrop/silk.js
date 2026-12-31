// One drawing buffer for the page, including the cards. Only visible pieces
// take a turn, and the copies survive when the browser reclaims the context.
import silkSource from './silk.glsl?raw';
import shapes from './shapes.glsl?raw';
import { calm, isDark } from '../app/motion.js';
const source = silkSource.replace('#include <shapes>', shapes);

function brush(gl) {
  const program = gl.createProgram();
  function add(type, code) {
    const shader = gl.createShader(type);
    gl.shaderSource(shader, code);
    gl.compileShader(shader);
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) console.warn('Silk', gl.getShaderInfoLog(shader));
    gl.attachShader(program, shader);
    gl.deleteShader(shader);
  }
  add(gl.VERTEX_SHADER, 'attribute vec2 at; void main() { gl_Position = vec4(at, 0., 1.); }');
  add(gl.FRAGMENT_SHADER, source);
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    console.warn('Silk', gl.getProgramInfoLog(program));
    return null;
  }
  gl.useProgram(program);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  const at = gl.getAttribLocation(program, 'at');
  gl.enableVertexAttribArray(at);
  gl.vertexAttribPointer(at, 2, gl.FLOAT, false, 0, 0);
  const uniform = (name) => gl.getUniformLocation(program, name);
  const pixel = uniform('pixel'), size = uniform('size'), time = uniform('time'), cut = uniform('cut'), dark = uniform('dark'), speck = uniform('speck'), focus = uniform('focus'), tint = uniform('tint');
  return (canvas, t) => {
    const { width, height, dataset } = canvas;
    gl.viewport(0, 0, width, height);
    gl.uniform2f(size, width, height);
    gl.uniform1f(time, t + Number(dataset.phase));
    gl.uniform1f(pixel, width / canvas.clientWidth);
    gl.uniform1f(speck, Math.max(1, width / canvas.clientWidth * .75));
    gl.uniform1i(cut, { card: 0, hero: 1, install: 2, valley: 3, coast: 4, sky: 5, footer: 6, cast: 7, branch: 8, dusk: 9, news: 10 }[dataset.cut]);
    gl.uniform1i(dark, isDark());
    // Who is chosen in it, if it follows somebody (parts/cast.js)
    if (canvas.halo) { gl.uniform4fv(focus, canvas.halo.at); gl.uniform3fv(tint, canvas.halo.tint); }
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    if (!gl.isContextLost()) canvas.getContext('2d').drawImage(gl.canvas, 0, gl.canvas.height - height, width, height, 0, 0, width, height);
  };
}

let add;
/** Lights these canvases. Those of a scene that is made later join the ones the page began with. */
export function silk(pieces) { add ??= studio() ?? (() => {}); pieces.forEach(add); }

function studio() {
  const sheet = document.createElement('canvas');
  const gl = sheet.getContext('webgl', { alpha: false, antialias: false, powerPreference: 'low-power' });
  if (!gl) return;
  const visible = new Set();
  let paint = brush(gl), frame = 0, last = 0, time = 6;
  const draw = () => {
    for (const canvas of visible) {
      if (!canvas.clientWidth || !canvas.clientHeight) continue;
      const w = canvas.clientWidth, h = canvas.clientHeight;
      const scale = Math.min(devicePixelRatio, 1.5, Math.sqrt(1350000 / (w * h)));
      const width = Math.round(w * scale), height = Math.round(h * scale);
      if (canvas.width !== width || canvas.height !== height) {
        canvas.width = width; canvas.height = height;
      }
      if (sheet.width < width) sheet.width = width;
      if (sheet.height < height) sheet.height = height;
      paint(canvas, time);
    }
  };
  function tick(now) {
    if (now - last >= 1000 / 30 - 1) {
      time += Math.min(now - last, 66) / 1000;
      last = now; draw();
    }
    frame = requestAnimationFrame(tick);
  }
  function wake() {
    cancelAnimationFrame(frame);
    if (!paint || !visible.size || gl.isContextLost()) return;
    draw();
    last = performance.now();
    if (!document.hidden && !calm.matches) frame = requestAnimationFrame(tick);
  }
  const sizes = new ResizeObserver(wake);
  const watch = new IntersectionObserver((entries) => {
    for (const e of entries) e.isIntersecting ? visible.add(e.target) : visible.delete(e.target);
    wake();
  });
  sheet.addEventListener('webglcontextlost', (e) => { e.preventDefault(); cancelAnimationFrame(frame); });
  sheet.addEventListener('webglcontextrestored', () => { paint = brush(gl); wake(); });
  document.addEventListener('visibilitychange', wake);
  calm.addEventListener('change', wake);
  new MutationObserver(wake).observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
  return (c) => { sizes.observe(c); watch.observe(c); c.addEventListener('repaint', wake); };
}
