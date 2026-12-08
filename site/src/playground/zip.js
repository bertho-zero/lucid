// The .zip of *Download project*: text files stored as they are, without compression, each with
// its CRC-32, then the central directory and its end record (PKWARE's APPNOTE, the subset that
// every unzip reads). Names in UTF-8, flagged as such; each file readable by all, as `lucidc new`
// writes them. A project is a few KB: compressing it would cost more code than it saves.
const CRC = new Uint32Array(256).map((_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c;
});
export function crc32(bytes) {
  let c = 0xffffffff;
  for (const b of bytes) c = CRC[(c ^ b) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

// `files`: [[path, text], …], the paths with `/`. The archive, as bytes.
export function zip(files, date = new Date()) {
  const utf8 = new TextEncoder();
  // The time and the day of MS-DOS, which a .zip keeps: two seconds apart, from 1980.
  const time = (date.getHours() << 11) | (date.getMinutes() << 5) | (date.getSeconds() >> 1);
  const day = (Math.max(0, date.getFullYear() - 1980) << 9) | ((date.getMonth() + 1) << 5) | date.getDate();
  const record = (size, fill) => {
    const view = new DataView(new ArrayBuffer(size));
    fill((at, value, bytes = 2) => (bytes === 4 ? view.setUint32(at, value, true) : view.setUint16(at, value, true)));
    return new Uint8Array(view.buffer);
  };
  const parts = [], directory = [];
  let offset = 0;
  for (const [path, text] of files) {
    const name = utf8.encode(path), data = utf8.encode(text), crc = crc32(data);
    // What the local header and the entry of the directory share, from `at`.
    const common = (set, at) => {
      set(at, 20); set(at + 2, 0x0800); set(at + 4, 0); set(at + 6, time); set(at + 8, day);
      set(at + 10, crc, 4); set(at + 14, data.length, 4); set(at + 18, data.length, 4);
      set(at + 22, name.length); set(at + 24, 0);
    };
    parts.push(record(30, set => { set(0, 0x04034b50, 4); common(set, 4); }), name, data);
    directory.push(record(46, set => {
      set(0, 0x02014b50, 4); set(4, 0x0314); common(set, 6);
      set(32, 0); set(34, 0); set(36, 0); set(38, 0o100644 * 0x10000, 4); set(42, offset, 4);
    }), name);
    offset += 30 + name.length + data.length;
  }
  const size = directory.reduce((n, part) => n + part.length, 0);
  const end = record(22, set => {
    set(0, 0x06054b50, 4); set(4, 0); set(6, 0); set(8, files.length); set(10, files.length);
    set(12, size, 4); set(16, offset, 4); set(20, 0);
  });
  const out = new Uint8Array(offset + size + end.length);
  let at = 0;
  for (const part of [...parts, ...directory, end]) { out.set(part, at); at += part.length; }
  return out;
}
