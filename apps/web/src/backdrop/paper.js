// The paper and what is out of focus, as grain.rs and `Mist` of press.rs make them. All of it is made once and then only shown.

// MARK: Grain

const PAPER = 256;
function hash(x, y, seed) {
    let n = Math.imul(x, 0x9e3779b1) ^ Math.imul(y, 0x85ebca77) ^ seed;
    n = Math.imul(n ^ n >>> 16, 0x7feb352d);
    n = Math.imul(n ^ n >>> 15, 0x846ca68b);
    return ((n ^ n >>> 16) >>> 8) / 16777215;
}
function grit(x, y, seed) {
    const fine = hash(x, y, seed) + hash(x, y, seed ^ 0x517cc1b7) - 1;
    const tooth = hash(x >> 1, y >> 1, seed ^ 0x94d049bb) + hash(x >> 1, y >> 1, seed ^ 0x2545f491) - 1;
    return fine * 0.72 + tooth * 0.28;
}
const tiles = [];
/// The tile of paper of one light, as a `url()`: a grain is a point, and it never moves nor slides.
export function paper(dark) {
    return tiles[+dark] ??= new Promise(done => {
        const tile = document.createElement('canvas'); tile.width = tile.height = PAPER;
        const pen = tile.getContext('2d'), all = pen.createImageData(PAPER, PAPER);
        for (let i = 0; i < PAPER * PAPER; i++) {
            const v = grit(i % PAPER, i / PAPER | 0, 0x59a30f21);
            all.data.fill(v > 0 ? 255 : 0, i * 4, i * 4 + 3);
            // A white speck on dark paper needs much less ink than a black one.
            all.data[i * 4 + 3] = Math.round(Math.abs(v) * (dark ? v > 0 ? 27 : 128 : v > 0 ? 118 : 34));
        }
        pen.putImageData(all, 0, 0);
        tile.toBlob(blob => done(`url(${URL.createObjectURL(blob)})`));
    });
}

// MARK: Out of focus

/// `fast_blur` of the image crate: three boxes in place of a bell, the edge repeated.
export function blur({ data, width, height }, sigma) {
    const ideal = Math.sqrt(4 * sigma * sigma + 1); let low = Math.floor(ideal); if (low % 2 === 0) low--;
    const many = Math.max(0, Math.round(0.75 * (low + 3) - 3 * sigma * sigma / (low + 1)));
    let from = data, to = new Uint8ClampedArray(data.length);
    const pass = (count, length, step, stride, radius) => {
        for (let c = 0; c < count; c++) for (let k = 0; k < 3; k++) {
            const base = c * stride + k, last = length - 1, at = i => from[base + Math.min(last, Math.max(0, i)) * step];
            let sum = at(0) * (radius + 1); for (let i = 1; i <= radius; i++) sum += at(i);
            for (let i = 0; i < length; i++) { to[base + i * step] = Math.floor(sum / (radius * 2 + 1) + 0.5); sum += at(i + radius + 1) - at(i - radius); }
        }
        [from, to] = [to, from === data ? new Uint8ClampedArray(data.length) : from];
    };
    for (let n = 0; n < 3; n++) {
        const half = Math.max(0, (n < many ? low : low + 2) - 1) >> 1, radius = half % 2 ? half : half + 1;
        pass(height, width, 4, width * 4, radius); pass(width, height, width * 4, 4, radius);
    }
    return { data: from, width, height };
}
const smooth = t => t * t * (3 - 2 * t), clamp = (v, a, b) => Math.min(b, Math.max(a, v));
/// How much out of focus a point is: all of it around the words, and less and less towards the corners.
function misty([w, h], middle, x, y) {
    const wide = clamp(Math.min(middle, w - middle), 260, 680);
    const far = (Math.abs((x - middle) / wide) ** 2.4 + Math.abs((y - h / 2) / (h / 2)) ** 2.4) ** (1 / 2.4);
    return 1 - 0.65 * smooth(clamp((far - 0.62) / 0.78, 0, 1));
}
/// The small print out of focus, cut on `to` for a window of `inside` whose words are around `middle`. `sheet` is the size of the
/// print and `moved` how far it is, `spare` what it goes past the edge, and `amount` goes from 0 to 100.
export function haze(to, mist, { inside, middle, sheet, moved, spare, amount }) {
    const STEP = 6, strength = amount / 100, { data, width, height } = blur(mist, mist.width * (0.003 + 0.080 * strength * strength));
    const opacity = 1 - (1 - strength) ** 3, room = inside.map(v => v + spare * 2);
    const [w, h] = room.map(v => Math.max(2, Math.ceil(v / STEP)));
    to.width = w; to.height = h;
    const pen = to.getContext('2d'), out = pen.createImageData(w, h);
    for (let y = 0, o = 0; y < h; y++) for (let x = 0; x < w; x++, o += 4) {
        const px = (x + 0.5) / w * room[0] - spare, py = (y + 0.5) / h * room[1] - spare;
        const u = clamp((0.5 + (px - inside[0] / 2 + moved) / sheet[0]) * width - 0.5, 0, width - 1), v = clamp((0.5 + (py - inside[1] / 2) / sheet[1]) * height - 0.5, 0, height - 1);
        const x0 = u | 0, y0 = v | 0, x1 = Math.min(x0 + 1, width - 1), y1 = Math.min(y0 + 1, height - 1), fx = u - x0, fy = v - y0;
        for (let k = 0; k < 3; k++) {
            const p = (a, b) => data[(b * width + a) * 4 + k];
            out.data[o + k] = Math.round((p(x0, y0) * (1 - fx) + p(x1, y0) * fx) * (1 - fy) + (p(x0, y1) * (1 - fx) + p(x1, y1) * fx) * fy);
        }
        out.data[o + 3] = Math.round(opacity * misty(inside, middle, px, py) * 255);
    }
    pen.putImageData(out, 0, 0);
}
