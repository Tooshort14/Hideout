// Every page at every window and text size: nothing may stick out, be cut off or lie on top of something else.
import { readFileSync } from 'node:fs';
import { board } from '../../server/board.js';
import { desk, done, goodNight, ok, samples, shots } from './desk.mjs';

const b = await board();
const d = await desk({ env: { FRIENDS: b.url, SEASON_DAY: '10', PRICES: `${samples}/api/prices.json`, GAMELIST: `${samples}/ingame/HelpManualV2AffixData` } });
await d.game(...goodNight(24));
await d.call('farm.end');
// The longest name a map can have.
await d.game(['map', '1121100', 'x1'], ['pick', [[100300, 12]]]);
await d.call('build.import', { text: readFileSync(`${samples}/api/rosa.tob1`, 'utf8') });
await d.call('build.change', { id: (await d.call('builds')).current.id, name: 'Frost Spike with a rather long name', author: 'Moose the Unreasonable' });
await d.call('friends.start', { group: 'The Hideout', name: 'Riley' });
const { invite } = await d.call('friends');
for (const name of ['Moose the Unreasonable', 'Tay', 'Big Dan']) {
  const { key } = await (await fetch(`${b.url}/join`, { method: 'POST', body: JSON.stringify({ invite, name }) })).json();
  const day = (n) => new Date(Date.now() - 6 * 3600_000 - n * 86_400_000 - new Date().getTimezoneOffset() * 60_000).toISOString().slice(0, 10);
  await fetch(`${b.url}/board`, { method: 'POST', headers: { authorization: `Bearer ${key}` }, body: JSON.stringify({ days: [0, 1, 2, 3, 4, 5, 6].map((n) => ({ day: day(n), fe: 12345 - n * 1111, ...(n === 3 ? { lucky: 'Netherrealm Resonance of the Deep', luckyFe: 4000 } : {}) })), playing: { map: 'Blistering Lava Sea', perHour: 11234 } }) });
}
await d.call('friends.hide', { on: false });
await d.call('settings.set', { helpers: { on: true } });

const p = await d.open('#/farm');
const pages = { farm: '#/farm', maps: '#/maps', bag: '#/bag', prices: '#/prices', builds: '#/builds', friends: '#/friends', minigames: '#/minigames', setup: '#/setup', nights: '#/nights', credits: '#/credits' };

/** What sticks out of the window or out of its own box, as people would see it. */
const trouble = () => p.evaluate(() => {
  const bad = [];
  for (const t of document.querySelectorAll('.wide')) if (t.scrollWidth > t.clientWidth + 1) bad.push(`a table is ${t.scrollWidth - t.clientWidth} too wide`);
  // Across a row this long the eye loses its line.
  const em = parseFloat(getComputedStyle(document.documentElement).fontSize);
  for (const t of document.querySelectorAll('main table')) if (t.clientWidth > 96 * em) bad.push(`a table is ${Math.round(t.clientWidth / em)} letters wide`);
  if (document.documentElement.scrollWidth > innerWidth + 1) bad.push(`the page is ${document.documentElement.scrollWidth} wide in a window of ${innerWidth}`);
  const inWide = (e) => { for (let x = e.parentElement; x; x = x.parentElement) { const o = getComputedStyle(x).overflowX; if (o === 'auto' || o === 'scroll') return true; } return false; };
  for (const e of document.querySelectorAll('main *')) {
    const r = e.getBoundingClientRect(), s = getComputedStyle(e);
    if (!r.width || !r.height || s.visibility === 'hidden' || e.closest('.unseen') || e.closest('svg')) continue;
    if (r.right > innerWidth + 1 && !inWide(e)) bad.push(`${e.tagName}.${e.className} "${(e.textContent ?? '').slice(0, 30)}" goes ${Math.round(r.right - innerWidth)} past the edge`);
    if (['BUTTON', 'H1', 'H2', 'KBD'].includes(e.tagName) && e.scrollWidth > e.clientWidth + 1 && s.display !== 'inline') bad.push(`${e.tagName} "${(e.textContent ?? '').slice(0, 30)}" is cut`);
  }
  const boxes = [...document.querySelectorAll('main button, main a, main input, main h1, main h2, main .big')].filter((e) => !e.closest('.unseen') && e.checkVisibility()).map((e) => [e, e.getBoundingClientRect()]).filter(([, r]) => r.width && r.height);
  for (let i = 0; i < boxes.length; i++) for (let j = i + 1; j < boxes.length; j++) {
    const [a, x] = boxes[i], [c, y] = boxes[j];
    if (a.contains(c) || c.contains(a)) continue;
    const w = Math.min(x.right, y.right) - Math.max(x.left, y.left), h = Math.min(x.bottom, y.bottom) - Math.max(x.top, y.top);
    if (w > 2 && h > 2) bad.push(`"${(a.textContent ?? '').slice(0, 24)}" lies on "${(c.textContent ?? '').slice(0, 24)}"`);
  }
  return [...new Set(bad)].slice(0, 6);
});

for (const [w, h] of [[860, 600], [1280, 860], [1920, 1080], [2560, 1440], [3440, 1440]]) {
  await p.setViewportSize({ width: w, height: h });
  for (const text of [0.7, 1, 1.5, 2]) {
    await d.call('settings.set', { text });
    for (const [name, hash] of Object.entries(pages)) {
      await p.evaluate((x) => { location.hash = x; }, hash);
      await p.waitForTimeout(name === 'friends' ? 250 : 120);
      const bad = await trouble();
      if (bad.length) ok(false, `${name} at ${w}x${h}, text ${text}: ${bad.join('; ')}`);
      if ((w === 1920 && text === 1) || (w === 2560 && text === 1.5) || (w === 860 && text === 1) || (w === 1280 && text === 2) || (w === 3440 && text === 1)) await p.screenshot({ path: `${shots}/size-${w}-${name}.png` });
    }
  }
}
ok(d.errors.length === 0, `no errors ${d.errors}`);
await d.close();
await b.stop();
done();
process.exit();
