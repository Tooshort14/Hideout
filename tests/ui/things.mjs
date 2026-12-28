// The real pictures of things, off the bag on your own screen. Until there are any, Hideout shows its own drawings.
import { FE, desk, done, ok, samples, shots } from './desk.mjs';

const PRICES = `${samples}/api/prices.json`;
const d = await desk({ env: { PRICES } });
await d.game(['new', 20 * 60000], ['give', 102, FE, 2263], ['give', 102, 5028, 2729], ['give', 102, 5011, 97], ['give', 102, 200029, 209], ['give', 102, 200028, 305], ['give', 102, 5140, 136], ['give', 102, 5201, 873],
  ['give', 103, 400007, 37], ['give', 103, 10200, 84], ['log', true], ['login', 'Riley'], ['town'], ['sort'], ['pay', [[400007, 1]]], ['map', '1121000', 'x1'], ['pick', [[FE, 12], [5011, 2]]], ['town'], ['sort']);
const p = await d.open('#/bag');
const strip = await d.open('#/over/bar', { width: 520, height: 60 });
const cards = p.getByRole('list', { name: 'In your bag' }).getByRole('listitem');
await cards.first().waitFor();
const real = (on) => on.locator('img[src^="data:image/png"]').count();
ok(await real(p) === 0 && await cards.locator('.of svg').count() === await cards.count(), 'before that every card has a drawing');
await p.getByText('Open your bag in the game once, and the real pictures come here.').waitFor();
ok(true, 'and it says how to get the real ones');
await p.screenshot({ path: `${shots}/things-drawn.png` });

await d.game(['see', 102, 0], ['view', 'PCBag', true]);
const until = async (test) => { for (let i = 0; i < 80; i++) { if (await test()) return true; await new Promise((r) => setTimeout(r, 100)); } return false; };
ok(await until(async () => await cards.locator('.of img').count() === 7), `with the bag open the real ones come by themselves: ${await cards.locator('.of img').count()} of 7`);
ok(await cards.locator('.of svg').count() === 2, 'what wasn\u2019t on the screen keeps its drawing');
ok(await p.getByText('Open your bag in the game once').count() === 0, 'and the hint is gone');
// The right picture on the right card: the pretend ones have a colour for each place.
const middle = (img) => img.evaluate(async (i) => { await i.decode(); const c = document.createElement('canvas'); c.width = i.naturalWidth; c.height = i.naturalHeight; const x = c.getContext('2d'); x.drawImage(i, 0, 0); return [...x.getImageData(c.width / 2, c.height / 2, 1, 1).data].slice(0, 3).join(); });
const color = (place) => { const n = place * 83; return [120 + n % 130, 30 + Math.floor(n / 7) % 200, 30 + Math.floor(n / 3) % 200].join(); };
const card = (name) => cards.filter({ hasText: name });
ok(await middle(card('Flame Elementium').locator('.of img')) === color(0) && await middle(card('Elixir of Oblivion').locator('.of img')) === color(2), 'every thing has its own');
ok(await p.locator('.worth .flame').count() > 5 && await p.locator('.worth svg.flame').count() === 0, 'FE next to a price is the real one too');
ok(await until(async () => await strip.locator('img.flame').count() === 1), 'also in the mini window');
await p.screenshot({ path: `${shots}/things-real.png` });
await strip.screenshot({ path: `${shots}/things-strip.png` });

await p.getByRole('button', { name: 'List' }).click();
await p.goto(`${d.url}/#/prices`);
await p.getByRole('searchbox').fill('of oblivion');
await p.getByRole('row').filter({ hasText: 'Elixir of Oblivion' }).locator('img.pic').waitFor();
ok(true, 'the price list has them');
await p.screenshot({ path: `${shots}/things-prices.png` });
await p.goto(`${d.url}/#/farm`);
await p.getByRole('list', { name: 'What dropped' }).locator('.of img').first().waitFor();
ok(await p.locator('.big img.flame').count() > 0, 'what dropped and what you made have them');
await p.screenshot({ path: `${shots}/things-farm.png` });

// The other part of the bag.
await d.game(['see', 103, 0]);
await p.goto(`${d.url}/#/bag`);
await p.reload();
ok(await until(async () => await real(p) > 0), 'they are there right away after a restart of the window');

// Switched off, the drawings are back.
await p.goto(`${d.url}/#/setup`);
await p.getByRole('heading', { name: 'How it looks and works' }).waitFor();
await p.screenshot({ path: `${shots}/things-setup.png`, fullPage: true });
const box = p.getByRole('checkbox', { name: 'Real pictures, from your own bag' });
ok(await box.isChecked(), 'there is a switch for it');
await box.click();
await p.goto(`${d.url}/#/bag`);
ok(await until(async () => await real(p) === 0), 'switched off, the drawings are back');
ok(d.errors.length === 0, `no errors ${d.errors.join(' | ')}`);
await d.close();
done();
