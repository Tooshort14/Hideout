// Every button and link has to stay readable: as it is, right after a click, and under the mouse.
import { readFileSync } from 'node:fs';
import { desk, done, goodNight, ok, samples } from './desk.mjs';

const d = await desk({ env: { PRICES: `${samples}/api/prices.json`, SEASON_DAY: '10' } });
await d.game(...goodNight(8));
await d.call('build.import', { text: readFileSync(`${samples}/api/rosa.tob1`, 'utf8') });
await d.call('settings.set', { helpers: { on: true } });
await d.call('craft.show', { on: true });

/** The contrast between an element's words and what's behind them, as it's drawn right now. */
const contrast = (e) => {
  const rgb = (c) => c.match(/[\d.]+/g).map(Number);
  const light = ([r, g, b]) => [r, g, b].map((v) => { const x = v / 255; return x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4; }).reduce((s, v, i) => s + v * [0.2126, 0.7152, 0.0722][i], 0);
  let back = null;
  for (let x = e; x && !back; x = x.parentElement) { const c = rgb(getComputedStyle(x).backgroundColor); if (c.length < 4 || c[3] > 0.5) back = c; }
  const [a, b] = [light(rgb(getComputedStyle(e).color)), light(back ?? [38, 39, 42])].sort((x, y) => y - x);
  return (a + 0.05) / (b + 0.05);
};
const bad = new Set();
/** Nothing is green anymore. Only a chest that is green in the game may be. */
const green = () => [...document.querySelectorAll('body, #app *')].filter((e) => !e.closest('[class*="r-green"]') && e.getClientRects().length).flatMap((e) => {
  const s = getComputedStyle(e);
  return [s.color, s.backgroundColor, s.borderTopColor, s.fill, s.stroke].concat(s.backgroundImage.match(/rgba?\([^)]*\)/g) ?? []).filter((c) => {
    const [r, g, b, a = 1] = (c.match(/[\d.]+/g) ?? [0, 0, 0, 0]).map(Number);
    return a > 0.05 && g > r * 1.08 && g > b * 1.04;
  }).map((c) => `${e.tagName}.${e.getAttribute('class') ?? ''} ${c}`);
});
async function look(page, where, box) {
  for (const g of [...new Set(await page.evaluate(green))].slice(0, 4)) bad.add(`${where} still has green: ${g}`);
  for (const e of await page.locator(`${box} button:not(:disabled), ${box} a`).all()) {
    if (!await e.isVisible()) continue;
    const name = `${where}, "${(await e.innerText() || await e.getAttribute('aria-label') || '').replace(/\s+/g, ' ').slice(0, 30)}"`;
    const plain = await e.evaluate(contrast);
    if (plain < 4.5) bad.add(`${name} has a contrast of ${plain.toFixed(1)}`);
    await e.hover({ force: true, timeout: 2000 }).catch(() => undefined);
    await page.evaluate(() => Promise.allSettled(document.getAnimations().map((a) => a.finished)));
    const under = await e.evaluate(contrast);
    if (under < 4.5) bad.add(`${name} under the mouse has a contrast of ${under.toFixed(1)}`);
  }
}

const p = await d.open('#/farm');
for (const page of ['farm', 'maps', 'bag', 'prices', 'builds', 'friends', 'minigames', 'setup', 'nights', 'credits']) {
  await p.evaluate((x) => { location.hash = `#/${x}`; }, page);
  await p.waitForTimeout(250);
  await look(p, page, '#app');
}
const o = await d.open('#/over/craft', { width: 520, height: 1000 });
await look(o, 'crafting window', '#app');
for (const game of ['arcana', 'mistville']) {
  await d.call('minigame.open', { game });
  const h = await d.open('#/over/helper', { width: 620, height: 1000 });
  await look(h, game, '#app');
  await h.close();
}
for (const b of bad) ok(false, b);

// The moment after a click: the words and what's behind them change together.
await p.evaluate(() => { location.hash = '#/farm'; });
await p.waitForTimeout(200);
await p.getByRole('link', { name: 'Bag' }).click();
const [color, back] = await (await p.waitForFunction(() => {
  const e = document.querySelector('nav a[aria-current]');
  return e?.textContent === 'Bag' && [getComputedStyle(e).color, getComputedStyle(e).backgroundColor];
}, null, { polling: 'raf' })).jsonValue();
ok(back === 'rgb(240, 190, 87)', `the page you pick is readable at once: ${color} on ${back}`);
ok(d.errors.length === 0, `no errors ${d.errors}`);
await d.close();
done();
process.exit();
