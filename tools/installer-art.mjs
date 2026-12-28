// Draws the installer's two pictures, app/nsis/side.bmp and top.bmp, with the app's own letters and flame.
// Needs the test server (`cargo build -p hideout-devserver`) and Python with Pillow, to write them as BMP.
import { execFileSync } from 'node:child_process';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { desk } from '../tests/ui/desk.mjs';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const flame = (size) => `<svg viewBox="4 0 16 22" height="${size}" style="display:block"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#FFE29C"/><stop offset="1" stop-color="#D3942B"/></linearGradient></defs><path fill="url(#g)" d="M12.5 1c.9 5 6.5 6.6 6.5 13a7 7 0 0 1-14 0c0-2.7 1.2-4.5 2.7-6 .2 2.30 1 3.4 2.2 3.8C9.2 7.60 10.2 4 12.50 1z"/><path fill="#17181A" d="M12.3 11.5c.3 2.2 2.7 3 2.7 5.2a3 3 0 0 1-6 0c0-1.90 1.6-2.5 3.3-5.2z"/></svg>`;
const ground = 'background:#26272A linear-gradient(118deg,#1D1E20 0 30%,transparent 30% 62%,#2E3034 62% 80%,transparent 80%)';
const art = {
  side: [164, 314, `<div style="width:164px;height:314px;box-sizing:border-box;${ground};padding:30px 18px 20px;display:flex;flex-direction:column">
    ${flame(104)}
    <p style="margin:auto 0 0;font-size:31px;font-weight:700;line-height:1;color:#F2F3F4">Hideout</p>
    <p style="margin:8px 0 0;font-size:14px;line-height:1.25;color:#BCC0C6">for Torchlight: Infinite</p>
    <div style="margin:18px -18px -20px;height:9px;background:linear-gradient(98deg,#FFD67C,#CB9634)"></div></div>`],
  top: [150, 57, `<div style="width:150px;height:57px;box-sizing:border-box;${ground};border-bottom:4px solid #F0BE57;display:flex;align-items:center;justify-content:center;gap:10px">${flame(32)}<p style="margin:0;font-size:23px;font-weight:700;line-height:1;color:#F2F3F4">Hideout</p></div>`],
};
const d = await desk();
const p = await d.open('#/farm');
for (const [name, [width, height, html]] of Object.entries(art)) {
  await p.setViewportSize({ width, height });
  await p.evaluate((h) => { document.body.innerHTML = h; document.body.style.margin = 0; document.body.style.background = '#26272A'; }, html);
  await p.evaluate(() => document.fonts.ready);
  const png = `/tmp/installer-${name}.png`;
  await p.screenshot({ path: png });
  execFileSync('python3', ['-I', '-c', 'import sys; from PIL import Image; Image.open(sys.argv[1]).convert("RGB").save(sys.argv[2], "BMP")', png, join(root, `app/nsis/${name}.bmp`)]);
}
await d.close();
process.exit();
