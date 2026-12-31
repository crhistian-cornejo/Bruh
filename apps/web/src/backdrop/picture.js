// A picture behind the words, as `soften` of backdrop.rs makes it: cut to the shape of the window, a little out of focus, and
// melting at its foot into its own colour, under the field and the last lines.
import { blur } from './paper.js';

/// How far up from its foot a picture melts, in points.
const FOOT = 460;
const mix = (a, b, t) => a + (b - a) * t;
/// The middle colour of a picture, as light as words need by day and as dark by night.
function air({ data }, dark) {
    const mean = [0, 0, 0], many = data.length / 4;
    for (let i = 0; i < data.length; i += 4) for (let k = 0; k < 3; k++) mean[k] += data[i + k] / many / 255;
    const tone = mean[0] * 0.2126 + mean[1] * 0.7152 + mean[2] * 0.0722, [level, most] = dark ? [0.15, 0.06] : [0.90, 0.07];
    const strong = Math.max(0.0001, ...mean.map(v => Math.abs(v - tone)));
    return mean.map(v => Math.round(Math.min(1, Math.max(0, level + (v - tone) * Math.min(0.8, most / strong))) * 255));
}
const loaded = new Map();
function load(url) {
    if (!loaded.has(url)) {
        const image = new Image(); image.crossOrigin = 'anonymous'; image.src = url;
        const ready = image.decode().then(() => image);
        ready.catch(() => loaded.delete(url));
        loaded.set(url, ready);
    }
    return loaded.get(url);
}
/// The picture for a window of these points, its small print and the colour of its air.
export async function soften(url, dark, w, h) {
    const image = await load(url), shape = Math.max(1, Math.round(w / h * 10)) / 10, foot = Math.min(FOOT, h * 0.55) / h;
    const small = Math.min(1, 960 / Math.max(image.naturalWidth, image.naturalHeight)), W = image.naturalWidth * small, H = image.naturalHeight * small;
    const cw = Math.max(1, Math.floor(W / H > shape ? H * shape : W)), ch = Math.max(1, Math.floor(W / H > shape ? H : W / shape));
    const sheet = document.createElement('canvas'); sheet.width = cw; sheet.height = ch;
    const pen = sheet.getContext('2d', { willReadFrequently: true }); pen.imageSmoothingQuality = 'high';
    pen.drawImage(image, (cw - W) / 2, (ch - H) / 2, W, H);
    const cut = pen.getImageData(0, 0, cw, ch), all = blur(cut, 2.2), far = blur(cut, 20), under = air(cut, dark);
    const from = Math.floor((1 - foot) * ch), tall = Math.max(1, ch - from);
    for (let y = from; y < ch; y++) {
        // It comes in with no edge and is whole before it gets to the field.
        const t = Math.min(1, (y - from) / tall / 0.5), there = t * t * (3 - 2 * t);
        for (let i = y * cw * 4, end = i + cw * 4; i < end; i += 4) for (let k = 0; k < 3; k++) all.data[i + k] = Math.floor(mix(all.data[i + k], mix(far.data[i + k], under[k], 0.6 * there), there));
    }
    for (let i = 3; i < all.data.length; i += 4) all.data[i] = 255;
    pen.putImageData(new ImageData(all.data, cw, ch), 0, 0);
    const mist = document.createElement('canvas'); mist.width = Math.max(1, Math.round(160 * shape)); mist.height = 160;
    const fine = mist.getContext('2d', { willReadFrequently: true }); fine.imageSmoothingQuality = 'high';
    fine.drawImage(sheet, 0, 0, mist.width, 160);
    return { near: sheet, mist: fine.getImageData(0, 0, mist.width, 160), air: under };
}
