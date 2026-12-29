// The real app on a real Windows PC: installs out/Hideout-setup.exe, starts it next to a pretend game, clicks through
// every page (tests/ui/walk.mjs) and takes pictures into out/windows. Only on GitHub's PC: it writes a pretend log where
// the game's own would be.
import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import { done, goodNight, ok } from '../ui/desk.mjs';
import { walk } from '../ui/walk.mjs';

const GAME = 'C:\\Program Files (x86)', LOG = join(GAME, 'Torchlight Infinite\\UE_game\\TorchLight\\Saved\\Logs\\UE_game.log');
if (process.platform !== 'win32' || !process.env.GITHUB_ACTIONS || existsSync(LOG)) {
  console.error('This is only for GitHub\u2019s own Windows PC, never for one with the game on it.');
  process.exit(1);
}
const { chromium } = createRequire(import.meta.url)('playwright');
const root = join(import.meta.dirname, '../..'), shots = join(root, 'out/windows');
mkdirSync(shots, { recursive: true });
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const ps = (...a) => ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', join(import.meta.dirname, 'pc.ps1'), ...a];
const pc = (...a) => { const r = spawnSync('powershell', ps(...a), { encoding: 'utf8' }); if (r.status !== 0) throw new Error(`pc.ps1 ${a}: ${r.stderr}`); return r.stdout.trim(); };
const until = async (test, ms = 30000) => { const end = Date.now() + ms; for (;;) { const v = await test(); if (v || Date.now() > end) return v; await wait(400); } };
let n = 0;
const file = (name) => join(shots, `${String(++n).padStart(2, '0')}-${name}.png`);
const started = [];
const start = (program, args, more = {}) => { const p = spawn(program, args, { stdio: 'inherit', ...more }); started.push(p); return p; };

try {
  const setup = spawnSync(join(root, 'out/Hideout-setup.exe'), ['/S']);
  const app = join(process.env.LOCALAPPDATA, 'Hideout\\hideout.exe');
  ok(setup.status === 0 && existsSync(app), `the installer puts the app on the PC (${setup.status})`);

  // A pretend night, in the log the app finds by itself.
  start(join(root, 'out/hideout-devserver.exe'), [GAME, '4599']);
  const game = async (...steps) => { const r = await fetch('http://127.0.0.1:4599/test', { method: 'POST', body: JSON.stringify(steps) }); if (!r.ok) throw new Error(`the pretend game: ${r.status}`); await wait(750); };
  await until(() => fetch('http://127.0.0.1:4599/').then(() => true, () => false));
  await game(...goodNight(31), ['now']);
  const inGame = join(root, 'out/in-the-game.png');
  start('powershell', ps('game', inGame));
  await wait(4000);

  // How the clicks get in. For the whole PC, because everything here runs as administrator, and since version 150 WebView2
  // takes this neither from the environment nor from the user then.
  const door = spawnSync('reg', ['add', 'HKLM\\Software\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments', '/v', 'hideout.exe', '/t', 'REG_SZ', '/d', '--remote-debugging-port=9222', '/f'], { encoding: 'utf8' });
  if (door.status !== 0) throw new Error(`reg: ${door.stderr}`);
  const hideout = start(app, []);
  ok(await until(() => fetch('http://127.0.0.1:9222/json/version').then((r) => r.ok, () => false), 60000), 'the app opens, and can be clicked');
  const browser = await chromium.connectOverCDP('http://127.0.0.1:9222');
  const pages = () => browser.contexts().flatMap((c) => c.pages());
  const p = await until(() => pages().find((x) => /#\/(?!over)/.test(x.url())));
  if (!p) throw new Error(`no main window among ${pages().map((x) => x.url())}`);
  p.setDefaultTimeout(10000);
  const errors = [];
  p.on('pageerror', (e) => errors.push(String(e)));
  p.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
  // Once more from the start, so nothing that goes wrong there is missed.
  await p.reload();
  await p.getByText('Reading the game.').waitFor({ timeout: 30000 });
  ok(true, 'and finds the game\u2019s log by itself');
  pc('restore'); await wait(1500);
  pc('picture', file('whole-screen'));

  pc('minimize'); await wait(2500);
  const over = pc('over');
  pc('picture', file('over-the-game'));
  ok(over.split(/\s+/).filter(Boolean).length === 1, `while you play, the mini window shows over the game: ${over || 'nothing there'}`);
  // The game in a window with a title bar, pulled down behind the taskbar.
  const [, tall] = pc('size').split(' ').map(Number), free = Number(pc('free'));
  writeFileSync(`${inGame}.window`, '');
  await wait(3000);
  const low = pc('over'), [left, top, , high] = low.split(',').map(Number);
  pc('picture', file('behind-the-taskbar'));
  ok(free < tall && left > 200 && top + high <= free, `with the game behind the taskbar at ${free} of ${tall}, the mini window stays above it: ${low || 'nothing there'}`);
  rmSync(`${inGame}.window`);
  await wait(2000);
  // Your bag, on the game's own screen: the pictures of what's in it.
  const [w, h] = pc('size').split(' ').map(Number);
  await game(['see', 103, 0, w, h, inGame]); await wait(1500);
  await game(['view', 'PCBag', true]);
  const real = () => p.locator('.thing .of img').count();
  const got = await until(real, 20000);
  pc('picture', file('the-bag-in-the-game'));
  ok(got > 0, `with your bag open in the game (${w}x${h}), Hideout has the real pictures: ${got}`);
  await game(['view', 'PCBag', false]);
  pc('restore'); await wait(1500);

  await walk(p, { ok, game, shot: (name) => p.screenshot({ path: file(name) }) });
  pc('picture', file('whole-screen-after'));
  ok(errors.length === 0, `no errors on the pages ${errors.join(' | ')}`);
  const problems = join(process.env.LOCALAPPDATA, 'app.hideout.companion\\problems.txt');
  ok(!existsSync(problems), `nothing in the app crashed ${existsSync(problems) ? readFileSync(problems, 'utf8') : ''}`);
  ok(hideout.exitCode === null, 'the app is still open');
} catch (e) {
  ok(false, String(e.stack ?? e));
  try { pc('picture', file('when-it-went-wrong')); } catch { /* there may be no screen left */ }
} finally {
  for (const s of started) spawnSync('taskkill', ['/PID', String(s.pid), '/T', '/F']);
}
done();
writeFileSync(join(shots, 'result.txt'), process.exitCode ? 'FAILED\n' : 'good\n');
process.exit(process.exitCode);
