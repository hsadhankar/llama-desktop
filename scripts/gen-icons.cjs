// Generates placeholder icons: llama head silhouette on a rounded indigo square.
// Output: src-tauri/icons/{32x32,128x128,128x128@2x,icon}.png + icon.ico + icon.icns
const zlib = require("zlib");
const fs = require("fs");
const path = require("path");

function crc32(buf) {
  let c, crc = 0xffffffff;
  for (let n = 0; n < buf.length; n++) {
    c = (crc ^ buf[n]) & 0xff;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    crc = c ^ (crc >>> 8);
  }
  return (crc ^ 0xffffffff) >>> 0;
}
function chunk(type, data) {
  const len = Buffer.alloc(4); len.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type), data]);
  const crc = Buffer.alloc(4); crc.writeUInt32BE(crc32(body));
  return Buffer.concat([len, body, crc]);
}
function png(size, rgba) {
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(size, 0); ihdr.writeUInt32BE(size, 4);
  ihdr[8] = 8; ihdr[9] = 6; // 8-bit RGBA
  const raw = Buffer.alloc(size * (size * 4 + 1));
  rgba.copy(raw);
  for (let y = 0; y < size; y++) {
    raw[y * (size * 4 + 1)] = 0; // filter: none
    rgba.copy(raw, y * (size * 4 + 1) + 1, y * size * 4, (y + 1) * size * 4);
  }
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", ihdr),
    chunk("IDAT", zlib.deflateSync(raw, { level: 9 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

function draw(size) {
  const px = Buffer.alloc(size * size * 4);
  const s = size / 512; // design in 512 space
  const inR = (x, y, cx, cy, r) => (x - cx) ** 2 + (y - cy) ** 2 <= r * r;
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      let r = 0, g = 0, b = 0, a = 0;
      const fx = (x + 0.5) / s, fy = (y + 0.5) / s;
      // rounded square background
      const rad = 96;
      const qx = Math.max(rad - fx, fx - (512 - rad), 0);
      const qy = Math.max(rad - fy, fy - (512 - rad), 0);
      if (qx * qx + qy * qy <= rad * rad) {
        // vertical gradient indigo
        const t = fy / 512;
        r = 67 + t * 20; g = 56 + t * 10; b = 202 + t * 40; a = 255;
      }
      // llama head: white rounded blob + ear + eye
      const head = inR(fx, fy, 256, 300, 110);
      const snout = inR(fx, fy, 256, 380, 70);
      const earL = inR(fx, fy, 200, 170, 34);
      const earR = inR(fx, fy, 312, 170, 34);
      if (head || snout || earL || earR) { r = 245; g = 245; b = 250; a = 255; }
      const eye = inR(fx, fy, 226, 280, 16) || inR(fx, fy, 292, 280, 16);
      if (eye) { r = 40; g = 40; b = 70; a = 255; }
      const i = (y * size + x) * 4;
      px[i] = r; px[i + 1] = g; px[i + 2] = b; px[i + 3] = a;
    }
  }
  return px;
}

const out = path.join(__dirname, "..", "src-tauri", "icons");
fs.mkdirSync(out, { recursive: true });

const sizes = { "32x32.png": 32, "128x128.png": 128, "128x128@2x.png": 256, "icon.png": 512 };
const pngs = {};
for (const [name, size] of Object.entries(sizes)) {
  const buf = png(size, draw(size));
  pngs[size] = buf;
  fs.writeFileSync(path.join(out, name), buf);
  console.log(name, buf.length, "bytes");
}

// ICO: single 256x256 PNG entry (PNG-compressed entries are valid in ICO)
const iconPng = pngs[256];
const icoHeader = Buffer.alloc(6);
icoHeader.writeUInt16LE(1, 2); // type: icon
icoHeader.writeUInt16LE(1, 4); // count
const icoEntry = Buffer.alloc(16);
icoEntry[0] = 0; // width 256 -> 0
icoEntry[2] = 0;
icoEntry.writeUInt16LE(1, 4); // planes
icoEntry.writeUInt16LE(32, 6); // bpp
icoEntry.writeUInt32LE(iconPng.length, 8);
icoEntry.writeUInt32LE(22, 12); // offset
fs.writeFileSync(path.join(out, "icon.ico"), Buffer.concat([icoHeader, icoEntry, iconPng]));
console.log("icon.ico written");

// ICNS: ic07 (128 PNG) + ic08 (256 PNG) entries
function icnsEntry(type, data) {
  const head = Buffer.alloc(8);
  head.write(type, 0);
  head.writeUInt32BE(data.length + 8, 4);
  return Buffer.concat([head, data]);
}
const e1 = icnsEntry("ic07", pngs[128]);
const e2 = icnsEntry("ic08", pngs[256]);
const total = 8 + e1.length + e2.length;
const icnsHeader = Buffer.alloc(8);
icnsHeader.write("icns", 0);
icnsHeader.writeUInt32BE(total, 4);
fs.writeFileSync(path.join(out, "icon.icns"), Buffer.concat([icnsHeader, e1, e2]));
console.log("icon.icns written");