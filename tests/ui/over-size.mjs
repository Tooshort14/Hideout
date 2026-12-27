// The windows over the game get their size while they're still hidden, so they show up right at once. The app itself is
// played by this test: it answers what the page asks and writes down the sizes the page gives its window.
import { desk, done, goodNight, ok } from './desk.mjs';

const d = await desk();
await d.game(...goodNight(3));

/** Runs in the page before anything else: the app's side of the talk, and a browser that is hidden. */
const pretend = (label) => {
  const calls = new Map(), hear = [];
  let next = 1;
  window.sizes = [];
  // Nobody watches sizes in a hidden window.
  window.ResizeObserver = class { observe() {} unobserve() {} disconnect() {} };
  window.tell = (topic, value) => hear.forEach((id) => calls.get(id)({ event: 'news', id, payload: { topic, value } }));
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label }, currentWebview: { label, windowLabel: label } },
    transformCallback: (f) => { calls.set(next, f); return next++; },
    async invoke(cmd, args) {
      if (cmd === 'call') {
        if (args.cmd === 'fit') { window.sizes.push(args.args); return window.stays ?? { right: false, bottom: true }; }
        if (args.cmd === 'drag') { window.drags = (window.drags ?? 0) + 1; return null; }
        const r = await fetch('/api/call', { method: 'POST', body: JSON.stringify(args) }), a = await r.json();
        if (!r.ok) throw a.error;
        return a.value;
      }
      if (cmd === 'plugin:event|listen') { hear.push(args.handler); return args.handler; }
      return null;
    },
  };
};
async function open(label) {
  const page = await d.context.newPage();
  page.on('pageerror', (e) => d.errors.push(String(e)));
  await page.addInitScript(pretend, label);
  await page.goto(`${d.url}/#/over/${label}`);
  await page.waitForTimeout(600);
  return page;
}
const inside = (p, what) => p.evaluate((w) => { const r = document.querySelector(w).getBoundingClientRect(); return [Math.ceil(r.width), Math.ceil(r.height)]; }, what);
const last = async (p) => { const s = (await p.evaluate(() => window.sizes)).at(-1); return s ? [s.width, s.height] : null; };
const mine = async (p, label) => (await p.evaluate(() => window.sizes)).every((s) => s.window === label);
const never = async (p) => (await p.evaluate(() => window.sizes)).every((s) => s.width > 0 && s.height > 0);

const say = await open('say');
ok(await never(say), 'a window with nothing in it yet is never made to have no size');
await say.evaluate(() => window.tell('say', { text: 'Saved their gloves, 7 lines', good: true }));
await say.waitForTimeout(150);
const short = await inside(say, '.saying');
ok(short[0] > 200 && String(await last(say)) === String(short), `a message has its size before it shows: ${await last(say)} for ${short}`);
await say.evaluate(() => window.tell('say', { text: 'Couldn\u2019t read that piece. Hold the mouse still on it, with its text open, and press the keys again', good: false }));
await say.waitForTimeout(150);
const long = await inside(say, '.saying');
ok(long[0] > short[0] && String(await last(say)) === String(long), `and so has the next one: ${await last(say)} for ${long}`);

const bar = await open('bar');
ok(String(await last(bar)) === String(await inside(bar, '.strip')), `so has the bar: ${await last(bar)}`);
await bar.evaluate(async () => window.tell('settings', await window.__TAURI_INTERNALS__.invoke('call', { cmd: 'settings.set', args: { bar: { big: true } } })));
await bar.waitForTimeout(150);
ok(String(await last(bar)) === String(await inside(bar, '.panel')), `and the panel it turns into: ${await last(bar)}`);
ok(await never(bar), 'never no size');

// Pulling the corner away from the one that stays: words and all grow, live, and it's kept.
for (const [big, what] of [[true, '.panel'], [false, '.strip']]) {
  await d.call('settings.set', { bar: { big, text: 1 } });
  await bar.evaluate(async () => window.tell('settings', await window.__TAURI_INTERNALS__.invoke('call', { cmd: 'settings', args: {} })));
  await bar.waitForTimeout(150);
  const [w, h] = await inside(bar, what), grip = await bar.locator('.grip').boundingBox();
  const x = grip.x + grip.width / 2, y = grip.y + grip.height / 2;
  ok(Math.abs(x - w) < 20 && y < h / 2 + 1, `the corner to pull is the top right one (${Math.round(x)}, ${Math.round(y)})`);
  await bar.mouse.move(x, y);
  await bar.mouse.down();
  // Halfway: already as big, and not kept yet.
  await bar.mouse.move(x + w * 0.25, y - h * 0.25, { steps: 5 });
  await bar.waitForTimeout(100);
  const half = await last(bar);
  ok(Math.abs(half[0] / w - 1.25) < 0.06, `it grows while you pull: ${w} to ${half[0]}`);
  ok((await d.call('settings')).bar.text === 1, 'and is only kept once you let go');
  await bar.mouse.move(x + w * 0.5, y - h * 0.5, { steps: 5 });
  await bar.mouse.up();
  await bar.waitForTimeout(150);
  const text = (await d.call('settings')).bar.text;
  ok(Math.abs(text - 1.5) < 0.06, `one and a half times as far makes it one and a half times as big: ${text}`);
  // Way too small.
  await bar.evaluate(async () => window.tell('settings', await window.__TAURI_INTERNALS__.invoke('call', { cmd: 'settings', args: {} })));
  const g = await bar.locator('.grip').boundingBox();
  await bar.mouse.move(g.x + g.width / 2, g.y + g.height / 2);
  await bar.mouse.down();
  await bar.mouse.move(1, 2000, { steps: 4 });
  await bar.mouse.up();
  await bar.waitForTimeout(150);
  ok((await d.call('settings')).bar.text === 0.5, 'half the usual size is the smallest');
}
// Dragged to the top right, the other corner is the one to pull, and that way is bigger.
await d.call('settings.set', { bar: { big: false, text: 1, at: [2900, 20], size: [300, 32] } });
await bar.evaluate(async () => { window.stays = { right: true, bottom: false }; window.tell('settings', await window.__TAURI_INTERNALS__.invoke('call', { cmd: 'settings', args: {} })); });
await bar.waitForTimeout(150);
{
  const [w, h] = await inside(bar, '.strip'), g = await bar.locator('.grip').boundingBox(), x = g.x + g.width / 2, y = g.y + g.height / 2;
  ok(x < 20 && y > h / 2 - 1, `then the corner to pull is the bottom left one (${Math.round(x)}, ${Math.round(y)})`);
  await bar.mouse.move(x, y);
  await bar.mouse.down();
  await bar.mouse.move(x - w * 0.4, y + h * 0.4, { steps: 4 });
  await bar.mouse.up();
  await bar.waitForTimeout(150);
  const text = (await d.call('settings')).bar.text;
  ok(Math.abs(text - 1.4) < 0.06, `away from the corner that stays is bigger: ${text}`);
}
// Holding it anywhere else drags it. Windows takes over the mouse then, so a second click is all the page gets to see of
// a double one.
await d.call('settings.set', { bar: { text: 1 } });
await bar.evaluate(async () => { window.drags = 0; window.tell('settings', await window.__TAURI_INTERNALS__.invoke('call', { cmd: 'settings', args: {} })); });
await bar.waitForTimeout(150);
const press = (detail) => bar.locator('.strip b').first().evaluate((e, detail) => e.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, button: 0, detail })), detail);
await press(1);
ok(await bar.evaluate(() => window.drags) === 1, 'holding it drags it');
await press(2);
await bar.waitForTimeout(200);
ok((await d.call('settings')).bar.big && await bar.evaluate(() => window.drags) === 1, 'a double click makes it the big one');
ok(await mine(bar, 'bar') && await mine(say, 'say'), 'each for its own window');
ok(d.errors.length === 0, `no errors ${d.errors}`);
await d.close();
done();
process.exit();
