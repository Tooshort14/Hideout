// The Friends page between two PCs and a few pretend friends, against the real server code.
import { board } from '../../server/board.js';
import { COMPASS, desk, done, goodNight, ok, shots } from './desk.mjs';

const text = (p) => p.locator('main').innerText();
const has = async (p, t) => (await text(p)).includes(t);
const until = async (f, ms = 6000) => { const end = Date.now() + ms; while (Date.now() < end) { if (await f().catch(() => false)) return true; await new Promise((r) => setTimeout(r, 100)); } return false; };

// Before the board is online.
{
  const d = await desk();
  const p = await d.open('#/friends');
  ok(await has(p, 'isn’t online yet'), 'says it when there is no board');
  ok((await p.locator('main button, main input').count()) === 0, 'and offers nothing that can’t work');
  await p.screenshot({ path: `${shots}/friends-not-online.png` });
  ok(d.errors.length === 0, `no errors ${d.errors}`);
  await d.close();
}

const b = await board();
const env = { FRIENDS: b.url, PRICES: process.env.PRICES ?? '' };
const [mine, tays] = [await desk({ env }), await desk({ env })];
const p = await mine.open('#/friends');
ok(await has(p, 'Join your friends') && await has(p, 'Start a group'), 'two ways in');
ok(await p.getByRole('button', { name: 'Join', exact: true }).isDisabled(), 'Join waits for an invite and a name');
await p.screenshot({ path: `${shots}/friends-enter.png` });
await p.getByLabel('Invite', { exact: true }).fill('AAAA-BBBB-CCCC');
await p.getByLabel('Your name').first().fill('Riley');
await p.getByRole('button', { name: 'Join', exact: true }).click();
ok(await until(() => has(p, 'That invite doesn’t work')), 'a wrong invite is said in words');

await mine.game(...goodNight(20));
await p.getByLabel('Name of the group').fill('The Hideout');
await p.getByRole('button', { name: 'Start it' }).click();
ok(await until(() => has(p, 'This week’s FE')), 'the group is there');
ok(await has(p, 'It’s only you so far'), 'and says it’s only you');
await p.screenshot({ path: `${shots}/friends-alone.png` });
await p.getByRole('button', { name: 'Invite a friend' }).first().click();
const invite = (await p.locator('.invite').innerText()).trim();
ok(/^[A-Z2-9]{4}-[A-Z2-9]{4}-[A-Z2-9]{4}$/.test(invite), `an invite: ${invite}`);
await mine.context.grantPermissions(['clipboard-read', 'clipboard-write']);
await p.getByRole('button', { name: 'Copy the invite' }).click();
ok(await until(async () => (await p.evaluate(() => navigator.clipboard.readText())) === invite), 'copied');
await p.screenshot({ path: `${shots}/friends-invite.png` });
await p.getByRole('dialog').getByRole('button', { name: 'Close' }).click();

// Tay joins on another PC.
const t = await tays.open('#/friends');
await t.getByLabel('Invite', { exact: true }).fill(` ${invite.toLowerCase()} `);
await t.getByLabel('Your name').first().fill('Tay');
await t.getByRole('button', { name: 'Join', exact: true }).click();
ok(await until(() => has(t, 'Riley')), 'Tay sees Riley');

// A price one of them checks in the game is there for the other.
ok(await has(p, 'Nobody checked a price yet'), 'says how price checks get there');
await tays.game(['new', 60000], ['log', true], ['login', 'Tay'], ['bag'], ['town'], ['now'], ['search', COMPASS, [0.7, 0.8, 0.9]]);
ok(await until(() => has(t, 'You, Sandlord Compass'), 30_000), 'a price check goes to the board by itself');
await mine.call('friends.hide', { on: false });
ok(await until(async () => /Tay, Sandlord Compass\s*0\.8 FE, just now/.test(await text(p))), 'and the friend sees it');
await p.goto(`${mine.url}/#/bag`);
await p.getByLabel('Price check').fill('sandlord comp');
ok(await until(async () => /Sandlord Compass\s+0\.8\s+0\.7\s+Tay$/m.test((await p.locator('tbody tr').allInnerTexts()).join('\n'))), 'in the bag it says who saw it');
await p.screenshot({ path: `${shots}/bag-seen-by-a-friend.png` });
await p.goto(`${mine.url}/#/friends`);

// The rest of the group, as in the design.
const local = (back) => { const d = new Date(Date.now() - 6 * 3600_000 - back * 86_400_000); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`; };
const week = (...fe) => fe.map((x, i) => x === null ? null : { day: local(6 - i), fe: x }).filter(Boolean);
const friend = async (name, body, build) => {
  const { key } = await (await fetch(`${b.url}/join`, { method: 'POST', body: JSON.stringify({ invite, name }) })).json();
  const h = { authorization: `Bearer ${key}` };
  await fetch(`${b.url}/board`, { method: 'POST', headers: h, body: JSON.stringify(body) });
  if (build) await fetch(`${b.url}/builds`, { method: 'POST', headers: h, body: JSON.stringify({ name: build, data: { name: build, pieces: [['Gloves', { name: 'Cold Hands', kind: 'STR Gloves', lines: ['+32% Evasion', '+20% Cold Damage', '+1 Cold Skill Level'] }], ['Belt', { name: 'Rope', lines: ['+6% Movement Speed'] }]] } }) });
  return h;
};
const lucky = week(null, 402, 120, 86, null, 171, 205);
lucky[0] = { ...lucky[0], lucky: 'Memory of the Lost King', luckyFe: 240 };
await friend('Moose', { days: week(212, 340, 198, null, 267, 155, 289), playing: { map: 'Glacial Abyss', perHour: 164 } }, 'Frost Spike');
await friend('Tay S', { days: lucky, playing: { map: 'Voidlands', perHour: 131 } }, 'Erosion Magus');
await friend('Big Dan', { days: week(180, null, 226, 174, null, null, 131) });
await friend('Rico', { days: week(97, 143, null, null, 110, 84, null) });
await friend('Jules', { hidden: true });
await p.reload();
await new Promise((r) => setTimeout(r, 21_000));
await p.reload();
ok(await until(() => has(p, 'Big Dan')), 'everyone shows up');
const rows = await p.locator('table.week tbody tr').allInnerTexts();
ok(/^Moose/.test(rows[0]) && /1,461$/.test(rows[0].trim()), `best week on top: ${JSON.stringify(rows[0])}`);
ok(/Jules\s+Hidden/.test(rows[rows.length - 1]), 'hidden at the bottom');
ok(await has(p, 'Circled means a lucky drop. Tay S found Memory of the Lost King on '), 'the lucky drop is explained');
ok(await has(p, 'Glacial Abyss') && await has(p, '164 an hour'), 'who is playing');
ok(!(await p.locator('section', { hasText: 'Playing now' }).innerText()).includes('Riley'), 'not yourself');
await p.screenshot({ path: `${shots}/friends.png` });
for (const [w, h] of [[1920, 1080], [900, 700]]) {
  await p.setViewportSize({ width: w, height: h });
  await p.screenshot({ path: `${shots}/friends-${w}.png` });
  ok(await p.evaluate(() => { const t = document.querySelector('.wide'); return document.documentElement.scrollWidth <= innerWidth && t.scrollWidth <= t.clientWidth; }), `fits at ${w}`);
}
await p.setViewportSize({ width: 1280, height: 860 });
await mine.call('settings.set', { text: 1.4 });
await p.waitForTimeout(400);
await p.screenshot({ path: `${shots}/friends-big-text.png` });
ok(await p.evaluate(() => { const t = document.querySelector('.wide'); return t.scrollWidth <= t.clientWidth; }), 'the whole week fits with big text');
await mine.call('settings.set', { text: 1 });

// Hiding.
await p.getByRole('button', { name: 'Hide my numbers' }).click();
ok(await until(() => has(p, 'Your friends don’t see your numbers')), 'your row says they are hidden');
await tays.call('friends.hide', { on: false });
ok(/Riley\s+Hidden/.test((await t.locator('table.week tbody tr').allInnerTexts()).join('\n')) || await until(async () => /Riley\s+Hidden/.test((await t.locator('table.week tbody tr').allInnerTexts()).join('\n'))), 'and Tay can’t see them');
await p.getByRole('button', { name: 'Show my numbers' }).click();
ok(await until(async () => !(await has(p, 'Your friends don’t see your numbers'))), 'shown again');

// Builds.
await p.locator('.lines > div', { hasText: 'Frost Spike' }).getByRole('button', { name: 'Copy' }).click();
ok(await until(async () => (await p.locator('h1').innerText()) === 'Copying Moose’s Frost Spike'), 'copied, and the Builds page shows it');
ok(await has(p, '0 of 4'), 'with its lines');
await p.getByRole('button', { name: 'Share', exact: true }).click();
ok(await p.getByRole('dialog').getByRole('button', { name: /Frost Spike/ }).getAttribute('aria-pressed') === 'true', 'sharing from Builds starts with that build');
await p.keyboard.press('Escape');
await p.goto(`${mine.url}/#/friends`);
await p.getByRole('button', { name: 'Share a build' }).click();
await p.getByLabel('Name your friends see').fill('My Spike');
await p.waitForTimeout(150);
await p.screenshot({ path: `${shots}/friends-share.png` });
await p.getByRole('button', { name: 'Share it' }).click();
ok(await until(() => has(p, 'You, My Spike')), 'shared');
await tays.call('friends.hide', { on: false });
ok(await until(() => has(t, 'Riley, My Spike')), 'Tay can copy it');
await p.locator('.lines > div', { hasText: 'My Spike' }).getByRole('button', { name: 'Stop sharing' }).click();
ok(await until(async () => !(await has(p, 'My Spike'))), 'and not shared anymore');

// The group.
await p.getByRole('button', { name: 'See the group' }).click();
await p.getByRole('dialog').waitFor();
await p.waitForTimeout(150);
await p.screenshot({ path: `${shots}/friends-group.png` });
const taysRow = p.getByRole('dialog').locator('.lines > div').filter({ has: p.getByText('Tay', { exact: true }) });
await taysRow.getByRole('button', { name: 'Take out' }).click();
await taysRow.getByRole('button', { name: 'Take out' }).click();
ok(await until(async () => (await taysRow.count()) === 0), 'Tay is out');
await tays.call('friends.hide', { on: false }).catch(() => undefined);
ok(await until(() => has(t, 'You’re not in that group anymore')), 'and Tay is told so');
await t.screenshot({ path: `${shots}/friends-gone.png` });

// Without internet you still see the last board.
await p.keyboard.press('Escape');
await b.stop();
await p.getByRole('button', { name: 'Hide my numbers' }).click();
ok(await until(() => has(p, 'Couldn\'t get online.')), 'no internet is said in words');
ok(await has(p, 'Big Dan') && await p.getByRole('button', { name: 'Hide my numbers' }).count() === 1, 'the board stays, and nothing claims to be hidden');
await p.screenshot({ path: `${shots}/friends-offline.png` });

ok(mine.errors.length + tays.errors.length === 0, `no errors ${[...mine.errors, ...tays.errors]}`);
await mine.close();
await tays.close();
done();
process.exit();
