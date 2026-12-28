// Sell or keep: what the last season says about what's in your bag, and the picture of how a price went.
import { FE, desk, done, ok, samples, shots } from './desk.mjs';

const PRICES = `${samples}/api/prices.json`;
const things = [['new', 60 * 60000], ['give', 102, FE, 812], ['give', 103, 10200, 84], ['give', 103, 5011, 60], ['give', 103, 10250, 90], ['give', 103, 5028, 210], ['give', 103, 400007, 37], ['give', 103, 6118, 12], ['log', true], ['login', 'Riley'], ['town'], ['sort']];
const bagOf = async (d) => { for (let i = 0; i < 60; i++) { const b = await d.call('bag'); if (b.season.day) return b; await new Promise((r) => setTimeout(r, 250)); } throw new Error('it never learned what day it is'); };
const shown = async (p) => (await p.getByRole('dialog').locator('.chart .key').innerText()).replace(/\s+/g, ' ');

// Season 14, the first one Hideout knows: there's nothing to go by yet.
{
  const d = await desk({ env: { PRICES }, now: Date.UTC(2026, 11, 24, 20), zone: 'America/Los_Angeles' });
  await d.game(...things);
  const p = await d.open('#/bag');
  const b = await bagOf(d);
  ok(b.season.day > 60 && !b.season.earlier, `it's day ${b.season.day} of season 14`);
  await p.getByText('Tips to sell or keep start with the new season on January 14').waitFor();
  ok(await p.getByRole('columnheader', { name: 'Sell or keep' }).count() === 0, 'without tips there is no empty column');
  await p.screenshot({ path: `${shots}/bag-this-season.png` });
  await p.getByRole('button', { name: 'Nightmare Compass' }).click();
  await p.getByText('So far it was worth the most around day 9: 0.67 FE.').waitFor();
  ok(/^Day \d+, today This season [\d.]+ FE$/.test(await shown(p)), `the picture starts with today: ${await shown(p)}`);
  await p.screenshot({ path: `${shots}/history-this-season.png` });
  await d.close();
}

// Day ten of the next one.
const d = await desk({ env: { PRICES, SEASON_DAY: '10' } });
await d.game(...things);
const p = await d.open('#/bag');
await bagOf(d);
await p.getByRole('heading', { name: 'Sell these first' }).waitFor();
const list = (await p.locator('.headed .lines p').allInnerTexts()).map((t) => t.replace(/\s+/g, ' '));
ok(list.length === 2 && /^Sandlord Compass about 3\d FE less in two weeks$/.test(list[0]) && /^Nightmare Compass about 1\d FE less in two weeks$/.test(list[1]), `first what costs you the most to keep: ${list}`);
ok(await p.getByText('Day 10 of the season.').isVisible(), 'it says what day it is');
const card = (name) => p.getByRole('list', { name: 'In your bag' }).getByRole('listitem').filter({ hasText: name });
const on = async (name) => (await card(name).innerText()).replace(/\s+/g, ' ').trim();
ok(await on('Nightmare Compass') === '84 Nightmare Compass 32.8 FE Sell' || /^84 Nightmare Compass [\d.]+ FE Sell$/.test(await on('Nightmare Compass')), `every thing has a card: ${await on('Nightmare Compass')}`);
ok(/ Keep$/.test(await on('Elixir of Oblivion')), `with what to do with it: ${await on('Elixir of Oblivion')}`);
ok(await p.locator('.side .chart').count() === 1 && await p.locator('.side').getByRole('heading', { name: 'Sandlord Compass' }).isVisible(), 'how the first one to sell went is there right away');
await p.screenshot({ path: `${shots}/bag-cards.png` });
await card('Nightmare Compass').getByRole('button').click();
await p.getByRole('dialog', { name: 'Nightmare Compass' }).waitFor();
ok(true, 'a card opens how its price went');
await p.keyboard.press('Escape');
await p.getByRole('button', { name: 'List', exact: true }).click();
await p.reload();
await p.getByRole('columnheader', { name: 'Price each' }).waitFor();
ok(true, 'or all of it in a list, and it remembers that');
const tip = async (name) => (await p.getByRole('row').filter({ has: p.getByRole('rowheader', { name }) }).locator('td').last().innerText()).trim();
ok(await tip('Nightmare Compass') === 'Sell', 'sell what fell last season');
ok(/^Keep until day 2\d$/.test(await tip('Elixir of Oblivion')), `keep what went up: ${await tip('Elixir of Oblivion')}`);
ok(await tip('Netherrealm resonance') === '' && await tip('Flame Elementium') === '', 'and nothing about what hardly moved');
await p.screenshot({ path: `${shots}/bag-tips.png` });

// The picture
await p.getByRole('rowheader', { name: 'Nightmare Compass' }).getByRole('button').click();
const box = p.getByRole('dialog', { name: 'Nightmare Compass' });
await box.getByText(/^Sell\. Last season it lost 3\d% in the two weeks after this day\. It was worth the most around day 9: 0\.67 FE\.$/).waitFor();
ok(/^Day 10, today This season [\d.]+ FE Last season 0\.69 FE$/.test(await shown(p)), `both seasons are named: ${await shown(p)}`);
ok(await box.locator('path:not(.area)').count() === 2, 'and drawn');
await p.screenshot({ path: `${shots}/history.png` });
const plot = await box.locator('svg').boundingBox();
await p.mouse.move(plot.x + plot.width / 2, plot.y + 60);
ok(/^Day 3\d This season no price Last season 0\.\d+ FE$/.test(await shown(p)), `under the mouse it says that day: ${await shown(p)}`);
await p.screenshot({ path: `${shots}/history-hover.png` });
await p.mouse.move(5, 5);
ok((await shown(p)).startsWith('Day 10, today'), 'and today again when the mouse is gone');
await box.getByRole('slider', { name: 'Day of the season' }).focus();
await p.keyboard.press('ArrowRight');
await p.keyboard.press('ArrowRight');
ok((await shown(p)).startsWith('Day 12 ') && /^Day 12\. This season: no price, Last season: 0\.52 FE$/.test(await box.getByRole('slider').getAttribute('aria-valuetext')), 'the arrow keys walk through the days');
await p.keyboard.press('Escape');
ok(await p.getByRole('dialog').count() === 0, 'Escape closes it');
await p.locator('.headed').getByRole('button', { name: 'Sandlord Compass' }).click();
await p.getByRole('dialog', { name: 'Sandlord Compass' }).waitFor();
ok(true, 'the list opens it too');
await p.keyboard.press('Escape');

// Anything else, with the price check
await p.getByRole('searchbox').fill('elixir of');
await p.getByRole('rowheader', { name: 'Elixir of Oblivion' }).waitFor();
ok(await p.getByText(/^Keep until day 2\d$/).isVisible(), 'the price check says it too');
await p.getByRole('button', { name: 'Elixir of Oblivion' }).click();
await p.getByText(/^Keep\. Last season it was worth 8\d% more around day 2\d\./).waitFor();
await p.screenshot({ path: `${shots}/history-keep.png` });
await p.keyboard.press('Escape');

// Whatever the window and the letters are, all of it fits.
for (const [w, h] of [[640, 600], [860, 600], [1280, 860]]) {
  await p.setViewportSize({ width: w, height: h });
  for (const text of [0.7, 1, 1.5, 2]) {
    await d.call('settings.set', { text });
    await p.waitForTimeout(120);
    await p.getByRole('button', { name: 'Elixir of Oblivion' }).click();
    await p.locator('dialog .chart svg').waitFor();
    await p.waitForTimeout(60);
    const out = await p.evaluate(() => {
      const box = document.querySelector('dialog'), b = box.getBoundingClientRect(), bad = [];
      if (box.scrollWidth > box.clientWidth + 1) bad.push(`it's ${box.scrollWidth - box.clientWidth} too wide`);
      for (const e of box.querySelectorAll('p, svg, text, button, h2')) { const r = e.getBoundingClientRect(); if (r.width && (r.right > b.right || r.left < b.left)) bad.push(`"${e.textContent.slice(0, 20)}" sticks out`); }
      const words = [...box.querySelectorAll('text')].map((e) => [e.textContent, e.getBoundingClientRect()]);
      for (let i = 0; i < words.length; i++) for (let j = i + 1; j < words.length; j++) {
        const [a, x] = words[i], [c, y] = words[j];
        if (Math.min(x.right, y.right) - Math.max(x.left, y.left) > 1 && Math.min(x.bottom, y.bottom) - Math.max(x.top, y.top) > 3) bad.push(`"${a}" lies on "${c}"`);
      }
      return bad;
    });
    if (out.length) ok(false, `the picture at ${w}x${h}, text ${text}: ${out.join('; ')}`);
    if (w === 640) await p.screenshot({ path: `${shots}/history-${w}-${text}.png` });
    await p.keyboard.press('Escape');
  }
}
await d.call('settings.set', { text: 1 });
ok(d.errors.length === 0, `no errors ${d.errors}`);
await d.close();
done();
process.exit();
