// Which maps pay best, alone and with friends, and what a night is called the morning after.
import { board } from '../../server/board.js';
import { ABYSS, BEACON, COMPASS, FE, desk, done, ok, samples, shots } from './desk.mjs';

const RESONANCE = 5028, LAVA = '1091100';
const b = await board();
const d = await desk({ env: { PRICES: `${samples}/api/prices.json`, FRIENDS: b.url } });
// The first time too, before anything was played: the page is never empty.
{
  const p = await d.open('#/setup');
  await p.waitForTimeout(500);
  const words = await p.evaluate(async () => {
    [...document.querySelectorAll('.menu a')].find((a) => a.textContent === 'Maps').click();
    await new Promise((r) => addEventListener('hashchange', r, { once: true }));
    await new Promise(requestAnimationFrame);
    return document.querySelector('main').innerText;
  });
  ok(words.includes('Which maps pay best'), `it\u2019s there at once: ${words.length} letters`);
  await p.close();
}
const p = await d.open('#/maps');
await p.getByText('No maps yet. Every map you finish shows up here by itself.').waitFor();
await p.screenshot({ path: `${shots}/maps-none.png` });
const many = (n, map, pay, fe, tag) => Array.from({ length: n }, (_, i) => [['pay', pay], ['map', map, `${tag}${i}`], ['wait', 100000], ['pick', [[FE, fe + (i % 3)]]], ['town'], ['wait', 5000]]).flat();
await d.game(['new', 170 * 60000], ['give', 103, BEACON, 90], ['give', 103, COMPASS, 90], ['give', 103, RESONANCE, 900], ['log', true], ['login', 'Riley'], ['town'], ['sort'],
  ...many(24, ABYSS, [[BEACON, 1], [COMPASS, 1]], 12, 'a'), ...many(21, ABYSS, [[BEACON, 1]], 6, 'b'), ...many(4, LAVA, [[BEACON, 1], [COMPASS, 2]], 30, 'c'));
const rows = () => p.locator('tbody tr:not(.part)');
await p.waitForFunction(() => document.querySelectorAll('tbody tr:not(.part)').length === 3, null, { timeout: 8000 });
const said = async (i) => (await rows().nth(i).innerText()).replace(/\s+/g, ' ').trim();
ok(/^Glacial Abyss 8-0, the best so far with Sandlord Compass 24 1:40 [\d.]+ \+[\d.]+ [\d.]+$/.test(await said(0)), `the best one first: ${await said(0)}`);
ok(/^Glacial Abyss 8-0 without compasses or probes 21 /.test(await said(1)), `the same map without them is another setup: ${await said(1)}`);
ok(/^Blistering Lava Sea 8-0 with Sandlord Compass, 2 4 of 20 /.test(await said(2)) && await p.getByText('Fewer than 20 maps, too few to say much').isVisible(), `and what there's too little of comes last: ${await said(2)}`);
await p.screenshot({ path: `${shots}/maps.png` });

// With friends
await d.call('friends.start', { group: 'The Hideout', name: 'Riley' });
const { invite } = await d.call('friends');
const { key } = await (await fetch(`${b.url}/join`, { method: 'POST', body: JSON.stringify({ invite, name: 'Tay' }) })).json();
const theirs = { name: 'Blistering Lava Sea', tier: '8-0', with: [[COMPASS, 2]], maps: 30, ms: 3000000, cost: 60, profit: 900, lucky: 1, luckyFe: 240, unknown: false };
await fetch(`${b.url}/board`, { method: 'POST', headers: { authorization: `Bearer ${key}` }, body: JSON.stringify({ season: 1601, setups: [theirs] }) });
await d.call('friends.hide', { on: false });
await p.getByRole('button', { name: 'With your friends', pressed: true }).waitFor();
ok(/^Blistering Lava Sea 8-0, the best so far with Sandlord Compass, 2 run by you and Tay and 1 lucky drop, 240 FE, not counted here 34 /.test(await said(0)), `together you know more: ${await said(0)}`);
await p.screenshot({ path: `${shots}/maps-friends.png` });
await p.getByRole('button', { name: 'Only yours' }).click();
ok(/^Glacial Abyss 8-0, the best so far/.test(await said(0)) && await rows().count() === 3, 'or only yours');
ok(d.errors.length === 0, `no errors ${d.errors}`);
await d.close();
await b.stop();

// The morning after
{
  const d = await desk({ now: Date.UTC(2026, 11, 20, 13), zone: 'America/Los_Angeles' });
  await d.game(['new', 60 * 60000], ['give', 103, BEACON, 20], ['log', true], ['login', 'Riley'], ['town'], ['sort'], ...many(3, ABYSS, [[BEACON, 1]], 9, 'n'), ['now'], ['town']);
  const p = await d.open('#/farm');
  ok(await p.getByRole('heading', { level: 1 }).innerText() === 'Tonight', 'at five in the morning it\u2019s still tonight');
  await d.at(Date.UTC(2026, 11, 20, 15));
  await d.game(['now'], ['town']);
  await p.getByRole('heading', { level: 1, name: 'Since last night' }).waitFor({ timeout: 5000 });
  ok(true, 'at seven it says since when');
  await d.at(Date.UTC(2026, 11, 20, 19));
  await p.getByRole('heading', { level: 1, name: 'No maps yet' }).waitFor({ timeout: 5000 });
  ok((await d.call('nights')).length === 1, 'three hours later it\u2019s with your other nights');
  await d.close();
}
done();
process.exit();
