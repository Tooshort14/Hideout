// Draws the installer's two pictures, app/nsis/side.bmp and top.bmp, with the app's own type and tally marks.
// Needs the test server (`cargo build -p hideout-devserver`) and Python with Pillow, to write them as BMP.
import { execFileSync } from 'node:child_process';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { desk } from '../tests/ui/desk.mjs';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const tally = (size) => `<svg viewBox="150 220 730 580" width="${size}" style="display:block"><g stroke="#F5F8F3" stroke-width="76" stroke-linecap="round" fill="none"><path d="M296 270 L266 754"/><path d="M432 262 L406 762"/><path d="M572 270 L550 754"/><path d="M712 262 L692 762"/></g><path d="M188 676 L836 356" stroke="#A6F0CB" stroke-width="76" stroke-linecap="round" fill="none"/></svg>`;
const art = {
  side: [164, 314, `<div style="width:164px;height:314px;box-sizing:border-box;background:#1F3B36;padding:26px 18px 20px;display:flex;flex-direction:column">
    ${tally(96)}
    <div style="flex:1;margin:22px 0 16px;background:repeating-linear-gradient(#4A655F 0 1px, transparent 1px 24px)"></div>
    <p style="margin:0;font-size:27px;font-weight:800;line-height:1;color:#F5F8F3">Hideout</p>
    <p style="margin:7px 0 0;font-size:12.5px;line-height:1.25;color:#C3D3CC">for Torchlight: Infinite</p></div>`],
  top: [150, 57, `<div style="width:150px;height:57px;box-sizing:border-box;background:#1F3B36;display:flex;align-items:center;justify-content:center;gap:11px">${tally(36)}<p style="margin:0;font-size:20px;font-weight:800;line-height:1;color:#F5F8F3">Hideout</p></div>`],
};
const d = await desk();
const p = await d.open('#/farm');
for (const [name, [width, height, html]] of Object.entries(art)) {
  await p.setViewportSize({ width, height });
  await p.evaluate((h) => { document.body.innerHTML = h; document.body.style.margin = 0; document.body.style.background = '#1F3B36'; }, html);
  await p.evaluate(() => document.fonts.ready);
  const png = `/tmp/installer-${name}.png`;
  await p.screenshot({ path: png });
  execFileSync('python3', ['-I', '-c', 'import sys; from PIL import Image; Image.open(sys.argv[1]).convert("RGB").save(sys.argv[2], "BMP")', png, join(root, `app/nsis/${name}.bmp`)]);
}
await d.close();
process.exit();
