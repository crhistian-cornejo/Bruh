// Small letters woven into two corners of a plain background, as letters.rs draws them: tight against the edges and gone before
// what is read. Among them, words and numbers of the trade come out of the signs, stay a while and go back to being cloth.
const LETTERS = '.:-=+*x%#', SIZE = 8, CELL = [5.2, 8], MELT = 0.46;
const WORDS = ['git', 'push', 'bruh', 'unwrap', '404', 'commit', '0x1f', 'merge', 'async', '200', 'rust', 'diff', '1010', 'await', 'cargo',
    'rebase', '127.0.0.1', 'fork', 'json', '3000', 'main', 'deploy', 'ssh', '0.0.1', 'stash', 'wgsl', 'mut', '8080', 'pull', 'sudo', 'npm', 'api'];
const SIGNS = '0123456789abcdefghijklmnopqrstuvwxyz.';
const LANES = 8, STAY = 11, TURNING = 0.6, READ = 1.5;

const smooth = v => { const t = Math.min(1, Math.max(0, v)); return t * t * (3 - 2 * t); };
/// The 8 by 8 matrix of Bayer, as a threshold from 0 to 1.
const BAYER = Array.from({ length: 64 }, (_, i) => { let v = 0; for (let b = 0, x = i & 7, y = i >> 3; b < 3; b++) v = v * 4 + [0, 2, 3, 1][(y >> b & 1) * 2 + (x >> b & 1)]; return (v + 0.5) / 64; });
/// How far a corner reaches along each side. It never gets to the middle.
const reach = (w, h) => [Math.min(w * 0.42, 460), Math.min(h * 0.46, 380)];
/// How full a cell is before the folds: what does not move.
const slope = (x, y, [wide, tall]) => x >= wide || y >= tall ? 0 : smooth(1 - ((x / wide) ** 0.56 + (y / tall) ** 0.56) ** (1 / 0.56));
function fullness(x, y, far, t) {
    const s = slope(x, y, far);
    if (s <= 0) return 0;
    const wave = 0.6 * Math.sin(x * 0.021 + y * 0.034 - t * 0.42) + 0.4 * Math.sin(x * 0.013 - y * 0.041 + t * 0.29);
    return Math.min(1, Math.max(0, s * 0.92 + wave * 0.24 * Math.sqrt(s)));
}
const shown = (full, threshold) => smooth((full - threshold * 0.36 - 0.01) / MELT) * (0.3 + 0.7 * full);
/// A number from 0 to 1 that is always the same for these three.
function chance(a, b, c) {
    let n = Math.imul(a, 0x9e3779b1) ^ Math.imul(b, 0x85ebca77) ^ Math.imul(c, 0xc2b2ae3d);
    n = Math.imul(n ^ n >>> 15, 0x2c1b3c6d);
    n = Math.imul(n ^ n >>> 12, 0x297a2d39);
    return ((n ^ n >>> 15) >>> 0) / 0xffffffff;
}
const middle = (column, row) => [(column + 0.5) * CELL[0], (row + 0.5) * CELL[1]];
/// The word of a lane of a corner at that moment. It keeps its place from the moment it comes until it goes.
function woven(corner, lane, far, t) {
    const own = corner * LANES + lane, turn = t / STAY + chance(own, 1, 7) + 1, round = Math.floor(turn), age = (turn - round) * STAY;
    const rows = Math.floor(Math.floor(far[1] / CELL[1]) / LANES), columns = Math.floor(far[0] / CELL[0]);
    for (let n = 0; n < 12; n++) {
        const pick = (what, of) => Math.floor(chance(own, round, n * 4 + what) * of);
        const word = WORDS[Math.min(pick(0, WORDS.length / LANES) * LANES + lane, WORDS.length - 1)];
        const row = lane + LANES * pick(1, Math.min(4, Math.max(1, rows))), column = pick(2, Math.floor(columns / 2));
        if (slope(...middle(column + word.length, row), far) > 0.16) return { word, row, column, age };
    }
}
/// What a letter of a word is at that age: cloth, a sign that turns, or itself.
function thread(age, letter) {
    const come = age - letter * 0.09, gone = come - (STAY - 2.4);
    return come < 0 || gone > TURNING ? 0 : come < TURNING || gone > 0 ? 1 : 2;
}
/// Weaves both corners in one ink, at the moment `t`. `strength` is what the fullest letter gets of it.
export function weave(canvas, width, height, ink, strength, t) {
    const scale = devicePixelRatio || 1, far = reach(width, height), pen = canvas.getContext('2d');
    const [w, h] = [Math.round(width * scale), Math.round(height * scale)];
    if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
    pen.setTransform(scale, 0, 0, scale, 0, 0); pen.clearRect(0, 0, width, height);
    if (far[0] < CELL[0] * 4) return;
    pen.font = `${SIZE}px Menlo, Consolas, monospace`; pen.fillStyle = ink;
    const words = [0, 1].map(corner => Array.from({ length: LANES }, (_, lane) => woven(corner, lane, far, t)));
    for (let row = 0; row < Math.floor(far[1] / CELL[1]); row++) for (let column = 0; column < Math.floor(far[0] / CELL[0]); column++) {
        const [x, y] = middle(column, row), full = fullness(x, y, far, t);
        if (full <= 0) continue;
        const cloth = shown(full, BAYER[(row & 7) * 8 + (column & 7)]), own = LETTERS[Math.min(LETTERS.length - 1, Math.floor(full * LETTERS.length))];
        // Above on the right, and the same turned half round below on the left.
        for (let corner = 0; corner < 2; corner++) {
            let sign = own, much = cloth;
            const at = words[corner][row % LANES];
            if (at && at.row === row && column >= at.column && column < at.column + at.word.length) {
                // Both are read from left to right, and above the columns are counted from the right.
                const letter = corner ? column - at.column : at.word.length - 1 - (column - at.column), read = READ * (0.26 + 0.74 * slope(x, y, far)), state = thread(at.age, letter);
                if (state === 1) { sign = SIGNS[Math.floor(chance(row, column, Math.floor(t * 7 + chance(row, column, corner))) * SIGNS.length) % SIGNS.length]; much = (much + read) / 2; }
                if (state === 2) { sign = at.word[letter]; much = read; }
            }
            // Fainter than this it is not seen, and there are many of them.
            if (strength * much < 0.006) continue;
            pen.globalAlpha = Math.min(1, strength * much);
            pen.fillText(sign, (corner ? x : width - x) - CELL[0] / 2, (corner ? height - y : y) + CELL[1] * 0.3);
        }
    }
}
