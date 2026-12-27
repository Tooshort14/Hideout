// Starts the test server with a pretend game and opens it in Chrome.
import { spawn } from 'node:child_process';
import { mkdtempSync, mkdirSync, rmSync } from 'node:fs';
import { createRequire } from 'node:module';
import { homedir, tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const { chromium } = createRequire(import.meta.url)('playwright');
const root = join(dirname(fileURLToPath(import.meta.url)), '../..');
/** Pictures and lists from the game. They aren't part of the project. */
export const samples = join(root, 'samples');
export const shots = join(root, 'out/shots');
mkdirSync(shots, { recursive: true });

export const FE = 100300, BEACON = 400007, COMPASS = 10250, ABYSS = '1091000';
let port = 4600 + Math.floor(Math.random() * 300);

/** When season 15 opens: six in the evening of January 14, 2027 in California. */
export const OPENS = Date.UTC(2027, 0, 15, 2);
const DAY = 86400000;

/** `now`: it's that time, for the server and for the pages. SEASON_DAY=10 is day ten of season 15, at this time of the day. */
export async function desk({ width = 1280, height = 860, env = {}, now, zone } = {}) {
  if (env.SEASON_DAY && !now) now = Date.UTC(2027, 0, 14 + Number(env.SEASON_DAY)) + Date.now() % DAY;
  let ahead = now ? now - Date.now() : 0;
  if (now) env = { ...env, NOW: String(now) };
  if (zone) env = { ...env, TZ: zone };
  const dir = mkdtempSync(join(tmpdir(), 'hideout-'));
  const home = ++port;
  // WINE=1 tries the Windows program instead (`cargo build -p hideout-devserver --target x86_64-pc-windows-gnu` first).
  const server = process.env.WINE
    ? spawn('/usr/lib/wine/wine64', [join(root, 'target/x86_64-pc-windows-gnu/debug/hideout-devserver.exe'), `Z:${dir}`, String(home)], { cwd: root, stdio: ['ignore', 'pipe', 'ignore'], env: { HOME: homedir(), PATH: '/usr/bin:/bin', WINEPREFIX: process.env.WINEPREFIX ?? join(homedir(), '.wine'), WINEDEBUG: '-all', TZ: process.env.TZ ?? 'UTC', ...env } })
    : spawn(join(root, 'target/debug/hideout-devserver'), [dir, String(home)], { stdio: ['ignore', 'pipe', 'inherit'], env: { ...process.env, ...env } });
  // Whatever happens to the test, its server goes with it.
  process.once('exit', () => server.kill());
  for (const s of ['SIGTERM', 'SIGINT']) process.once(s, () => process.exit(1));
  await new Promise((ok) => server.stdout.once('data', ok));
  const url = `http://127.0.0.1:${home}`;
  const browser = await chromium.launch();
  const context = await browser.newContext({ viewport: { width, height }, timezoneId: zone });
  const errors = [];
  const open = async (hash = '#/farm', size) => {
    const page = await context.newPage();
    if (size) await page.setViewportSize(size);
    if (ahead) await page.addInitScript((ahead) => {
      const Real = Date;
      globalThis.ahead = ahead;
      globalThis.Date = class extends Real {
        constructor(...a) { if (a.length) super(...a); else super(Real.now() + globalThis.ahead); }
        static now() { return Real.now() + globalThis.ahead; }
      };
    }, ahead);
    page.on('pageerror', (e) => errors.push(String(e)));
    page.on('console', (m) => { if (m.type() === 'error' && !/400|favicon/.test(m.text())) errors.push(m.text()); });
    await page.goto(`${url}/${hash}`);
    await page.waitForFunction(() => document.getElementById('app').childElementCount > 0);
    await page.evaluate(() => document.fonts.ready);
    return page;
  };
  const game = async (...steps) => { await fetch(`${url}/test`, { method: 'POST', body: JSON.stringify(steps) }); await new Promise((r) => setTimeout(r, 750)); };
  const call = async (cmd, args = {}) => { const r = await fetch(`${url}/api/call`, { method: 'POST', body: JSON.stringify({ cmd, args }) }); const j = await r.json(); if (!r.ok) throw new Error(j.error); return j.value; };
  /** Moves everybody's clock. */
  const at = async (time) => {
    ahead = time - Date.now();
    for (const p of context.pages()) await p.evaluate((a) => { globalThis.ahead = a; }, ahead);
    await game(['clock', time]);
  };
  const close = async () => { await browser.close(); server.kill(); rmSync(dir, { recursive: true, force: true }); };
  return { url, dir, open, game, at, call, close, errors, context };
}

let bad = 0;
export function ok(test, what) {
  if (test) console.log(`  ok  ${what}`);
  else { bad++; console.log(`  NO  ${what}`); }
}
export function done() {
  console.log(bad ? `${bad} FAILED` : 'all good');
  process.exitCode = bad ? 1 : 0;
}

/** A night like the one in the design: 31 maps in 1 hour 46, one lucky drop. */
export function goodNight(maps = 31) {
  const steps = [['new', 107 * 60000], ['give', 102, FE, 94], ['give', 103, BEACON, 37], ['give', 103, COMPASS, 90], ['give', 103, 6118, 12], ['give', 103, 5011, 60], ['log', true], ['login', 'Riley'], ['town'], ['sort']];
  const each = Math.floor((106 * 60000 - 60000) / maps);
  for (let i = 0; i < maps; i++) {
    const inside = 130000 + ((i * 37) % 60) * 1000;
    steps.push(['pay', [[BEACON, 1], [COMPASS, 1]]], ['map', ABYSS, `m${i}`], ['wait', Math.floor(inside * 0.5)], ['pick', [[FE, 3 + (i % 5)]]], ['wait', 9000], ['pick', [[5011, 1 + (i % 3)]]]);
    if (i % 4 === 1) steps.push(['pick', [[6118, 1]]], ['pick', [[100200, 40]]]);
    if (i % 9 === 3) steps.push(['pick', [[777123, 1]]]);
    if (i === maps - 2) steps.push(['pick', [[990005, 1]]]);
    steps.push(['wait', Math.floor(inside * 0.5) - 9000]);
    if (i < maps - 1) steps.push(['town'], ['wait', Math.max(1000, each - inside)]);
  }
  return steps;
}
