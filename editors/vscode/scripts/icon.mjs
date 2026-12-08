// The icon of the extension, images/icon.png, 256×256: the logo of the site in its dark version,
// site/src/assets/logo-dark.svg, on a tile of the site's dark background (oklch(0.185 0.02 220),
// #081519). The logo is a few rectangles, which this script draws itself, each pixel sampled 4×4
// times: the same PNG on every machine, with no dependency.
//
//   node scripts/icon.mjs           writes images/icon.png
//   node scripts/icon.mjs --check   fails if images/icon.png is not the icon drawn now
import {mkdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {deflateSync, inflateSync, crc32} from 'node:zlib';

const here = join(import.meta.dirname, '..');
const logo = join(here, '../../site/src/assets/logo-dark.svg');
const out = join(here, 'images/icon.png');
const SIZE = 256, TILE = [0x08, 0x15, 0x19], TILE_RADIUS = 46, LOGO = 0.8;

// The rectangles of the logo, in its viewBox of 32 units; anything else is refused.
const svg = readFileSync(logo, 'utf8');
if (!/viewBox="0 0 32 32"/.test(svg) || /<(path|circle|ellipse|polygon|line|g)\b/.test(svg)) throw new Error(`${logo}: not the rectangles this script draws`);
const rects = [...svg.matchAll(/<rect\b([^>]*)\/>/g)].map(([, attributes]) => {
  const a = Object.fromEntries([...attributes.matchAll(/([\w-]+)="([^"]*)"/g)].map(([, k, v]) => [k, v]));
  const colour = (/** @type {string | undefined} */ c) => (c && c !== 'none' ? [1, 3, 5].map(i => parseInt(c.slice(i, i + 2), 16)) : null);
  return {x: +a.x, y: +a.y, w: +a.width, h: +a.height, r: +(a.rx ?? 0), fill: colour(a.fill), stroke: colour(a.stroke),
    width: +(a['stroke-width'] ?? 0), opacity: +(a['fill-opacity'] ?? 1)};
});

// Inside a rounded rectangle.
/** @param {number} px @param {number} py @param {number} x @param {number} y @param {number} w @param {number} h @param {number} r */
function inside(px, py, x, y, w, h, r) {
  if (px < x || py < y || px > x + w || py > y + h) return false;
  const cx = Math.min(Math.max(px, x + r), x + w - r), cy = Math.min(Math.max(py, y + r), y + h - r);
  return (px - cx) ** 2 + (py - cy) ** 2 <= r * r;
}
// The colour at a point of the canvas, in pixels, or null outside the tile.
/** @param {number} px @param {number} py @returns {number[] | null} */
function colour(px, py) {
  if (!inside(px, py, 0, 0, SIZE, SIZE, TILE_RADIUS)) return null;
  let c = TILE;
  const scale = (SIZE * LOGO) / 32, offset = (SIZE * (1 - LOGO)) / 2;
  const [u, v] = [(px - offset) / scale, (py - offset) / scale];
  for (const r of rects) {
    let paint = null;
    if (r.fill && inside(u, v, r.x, r.y, r.w, r.h, r.r)) paint = r.fill;
    const half = r.width / 2;
    if (r.stroke && inside(u, v, r.x - half, r.y - half, r.w + r.width, r.h + r.width, r.r + half)
      && !inside(u, v, r.x + half, r.y + half, r.w - r.width, r.h - r.width, Math.max(r.r - half, 0))) paint = r.stroke;
    if (paint) c = c.map((base, i) => base + (paint[i] - base) * (r.fill === paint ? r.opacity : 1));
  }
  return c;
}

// The pixels, RGBA, each the mean of 16 samples.
function pixels() {
  const data = Buffer.alloc(SIZE * SIZE * 4);
  for (let y = 0; y < SIZE; y++) for (let x = 0; x < SIZE; x++) {
    const sum = [0, 0, 0, 0];
    for (let j = 0; j < 4; j++) for (let i = 0; i < 4; i++) {
      const c = colour(x + (i + 0.5) / 4, y + (j + 0.5) / 4);
      if (c) { sum[0] += c[0]; sum[1] += c[1]; sum[2] += c[2]; sum[3] += 1; }
    }
    const at = (y * SIZE + x) * 4;
    for (let k = 0; k < 3; k++) data[at + k] = sum[3] ? Math.round(sum[k] / sum[3]) : 0;
    data[at + 3] = Math.round((255 * sum[3]) / 16);
  }
  return data;
}

// A PNG of RGBA rows, each with filter 0.
/** @param {Buffer} data */
function png(data) {
  const chunk = (/** @type {string} */ type, /** @type {Buffer} */ body) => {
    const head = Buffer.alloc(4); head.writeUInt32BE(body.length);
    const tail = Buffer.alloc(4); tail.writeUInt32BE(crc32(Buffer.concat([Buffer.from(type), body])));
    return Buffer.concat([head, Buffer.from(type), body, tail]);
  };
  const header = Buffer.alloc(13);
  header.writeUInt32BE(SIZE, 0); header.writeUInt32BE(SIZE, 4); header.set([8, 6, 0, 0, 0], 8);
  const rows = Buffer.concat(Array.from({length: SIZE}, (_, y) => Buffer.concat([Buffer.from([0]), data.subarray(y * SIZE * 4, (y + 1) * SIZE * 4)])));
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', header), chunk('IDAT', deflateSync(rows, {level: 9})), chunk('IEND', Buffer.alloc(0))]);
}
// The pixels of a PNG that `png` wrote.
/** @param {Buffer} file */
function decoded(file) {
  const idat = [];
  for (let at = 8; at < file.length; ) {
    const length = file.readUInt32BE(at), type = file.toString('latin1', at + 4, at + 8);
    if (type === 'IDAT') idat.push(file.subarray(at + 8, at + 8 + length));
    at += 12 + length;
  }
  const rows = inflateSync(Buffer.concat(idat));
  return Buffer.concat(Array.from({length: SIZE}, (_, y) => rows.subarray(y * (SIZE * 4 + 1) + 1, (y + 1) * (SIZE * 4 + 1))));
}

const drawn = pixels();
if (process.argv.includes('--check')) {
  if (!decoded(readFileSync(out)).equals(drawn)) {
    console.error(`${out} is not the icon drawn from ${logo}: node scripts/icon.mjs writes it`);
    process.exit(1);
  }
} else {
  mkdirSync(join(here, 'images'), {recursive: true});
  writeFileSync(out, png(drawn));
}
