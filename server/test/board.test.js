import assert from 'node:assert/strict';
import { after, before, test } from 'node:test';
import { board } from '../board.js';

let b;
before(async () => { b = await board(); });
after(() => b.stop());

// A connection for each question: after something too big the server hangs up, and the next one must not go out on that.
const ask = async (method, path, body, key) => {
  const r = await fetch(b.url + path, { method, headers: { connection: 'close', ...(key ? { authorization: `Bearer ${key}` } : {}) }, body: body === undefined ? undefined : typeof body === 'string' ? body : JSON.stringify(body) });
  return { status: r.status, ...(await r.json()) };
};
const start = async (group = 'The Hideout', name = 'Moose') => (await ask('POST', '/start', { group, name })).key;
const see = (key) => ask('GET', '/board', undefined, key);
const today = new Date().toISOString().slice(0, 10);

test('a group, an invite, and a friend who joins', async () => {
  const moose = await start();
  assert.match(moose, /^[A-Z0-9]{32}$/);
  const { invite, group, members } = await see(moose);
  assert.equal(group, 'The Hideout');
  assert.match(invite, /^[A-Z2-9]{4}-[A-Z2-9]{4}-[A-Z2-9]{4}$/);
  assert.deepEqual(members.map((m) => [m.name, m.me, m.maker]), [['Moose', true, true]]);

  assert.equal((await ask('POST', '/join', { invite: 'AAAA-BBBB-CCCC', name: 'Tay' })).status, 404);
  assert.match((await ask('POST', '/join', { invite, name: ' moose ' })).error, /already uses/);
  // Typed by hand: small letters, no dashes.
  const tay = (await ask('POST', '/join', { invite: invite.toLowerCase().replaceAll('-', ' '), name: 'Tay' })).key;
  assert.deepEqual((await see(tay)).members.map((m) => [m.name, m.me]), [['Moose', false], ['Tay', true]]);
});

test('numbers show, hide and are really gone when hidden', async () => {
  const key = await start('Two', 'Rico');
  const days = [{ day: today, fe: 289.4, lucky: 'Mist Essence', luckyFe: 64 }, { day: '2026-13-45x', fe: 1 }, { day: '2020-01-01', fe: 5 }, { day: '2099-01-01', fe: 5 }];
  let v = await ask('POST', '/board', { days, playing: { map: 'Glacial Abyss', perHour: 164 } }, key);
  assert.equal(v.members[0].days.length, 1, 'old, broken and faraway days are left out');
  assert.deepEqual({ ...v.members[0].days[0] }, { day: today, fe: 289.4, lucky: 'Mist Essence', luckyFe: 64 });
  assert.equal(v.members[0].playing.map, 'Glacial Abyss');
  v = await ask('POST', '/board', { days: [{ day: today, fe: 300 }] }, key);
  assert.deepEqual([v.members[0].days[0].fe, v.members[0].days[0].lucky, v.members[0].playing], [300, null, null]);
  v = await ask('POST', '/board', { hidden: true, days, playing: { map: 'x' } }, key);
  assert.deepEqual([v.members[0].hidden, v.members[0].days, v.members[0].playing], [true, [], null]);
  const id = v.members[0].id;
  assert.equal((await b.db.prepare('SELECT COUNT(*) AS n FROM days WHERE member = ?').bind(id).first()).n, 0);
  v = await ask('POST', '/board', { days }, key);
  assert.equal(v.members[0].days.length, 0, 'staying hidden needs no reminder');
  v = await ask('POST', '/board', { hidden: false, days }, key);
  assert.equal(v.members[0].days.length, 1);
});

test('a price check counts for the whole group', async () => {
  const now = Date.now(), moose = await start('Prices', 'Moose');
  const { invite } = await see(moose);
  const tay = (await ask('POST', '/join', { invite, name: 'Tay' })).key;
  const tell = async (key, season, ...checks) => (await ask('POST', '/board', { season, checks: checks.map(([item, price, at]) => ({ item, price, at })) }, key));
  const seen = (v) => v.checks.map((c) => [c.item, c.price, v.members.find((m) => m.id === c.who).name]);
  assert.deepEqual((await see(moose)).checks, []);
  await tell(moose, 1701, [400015, 1.4, now - 5000], [5028, 0.05, now - 9000]);
  assert.deepEqual(seen(await tell(tay, 1701)), [[400015, 1.4, 'Moose'], [5028, 0.05, 'Moose']], 'the newest first');
  // The newest one counts, whoever did it, also when an older one comes in late.
  assert.deepEqual(seen(await tell(tay, 1701, [5028, 0.07, now - 1000], [400015, 9, now - 6000])), [[5028, 0.07, 'Tay'], [400015, 1.4, 'Moose']]);
  assert.equal((await see(moose)).checks[0].at, now - 1000);
  // Someone who hasn't logged in to the new season yet sees the one they're in.
  assert.deepEqual(seen(await tell(tay, 1601, [5028, 0.5, now - 500])), [[5028, 0.5, 'Tay']]);
  assert.deepEqual(seen(await see(tay)), [[5028, 0.5, 'Tay']], 'looking stays in that season');
  assert.deepEqual(seen(await tell(moose, 1701)), [[5028, 0.07, 'Tay'], [400015, 1.4, 'Moose']]);
  // Nonsense stays out: no price, no item, from the day after tomorrow, from three weeks ago.
  const odd = [[1, 0, now], [2, -1, now], [3, 'x', now], [4.5, 1, now], ['5', 1, now], [6, 1, now + 2 * 86400_000], [7, 1, now - 21 * 86400_000], [8, 1e12, now], [-9, 1, now], [10, 1]];
  assert.equal((await tell(moose, 1701, ...odd)).checks.length, 2);
  assert.equal((await ask('POST', '/board', { season: 1701, checks: 'all' }, moose)).status, 200);
  assert.equal((await ask('POST', '/board', { season: 'x', checks: [{ item: 11, price: 1, at: now }] }, moose)).checks.length, 2, 'without a season it says nothing');
  assert.equal((await tell(moose, 1701, ...Array.from({ length: 900 }, (_, i) => [1000 + i, 1, now - i]))).checks.length, 302, 'no more than 300 at a time');
  assert.equal((await see(await start('Elsewhere', 'Rico'))).checks.length, 0);
});

test('price checks go when you hide, and when you leave', async () => {
  const now = Date.now(), moose = await start('Quiet', 'Moose');
  const tay = (await ask('POST', '/join', { invite: (await see(moose)).invite, name: 'Tay' })).key;
  const [mine, tays] = [{ item: 1, price: 2, at: now - 10 }, { item: 2, price: 3, at: now - 20 }];
  await ask('POST', '/board', { season: 1701, checks: [tays] }, tay);
  assert.equal((await ask('POST', '/board', { season: 1701, checks: [mine] }, moose)).checks.length, 2);
  assert.deepEqual((await ask('POST', '/board', { season: 1701, hidden: true, checks: [mine] }, moose)).checks.map((c) => c.item), [2], 'you still see theirs');
  assert.equal((await ask('POST', '/board', { season: 1701, checks: [mine] }, moose)).checks.length, 1, 'staying hidden needs no reminder');
  assert.equal((await ask('POST', '/board', { season: 1701, hidden: false, checks: [mine] }, moose)).checks.length, 2);
  await ask('DELETE', '/me', undefined, tay);
  assert.deepEqual((await see(moose)).checks.map((c) => c.item), [1]);
});

test('the maps you run show to your group, for the season you\u2019re in', async () => {
  const moose = await start('Maps', 'Moose');
  const tay = (await ask('POST', '/join', { invite: (await see(moose)).invite, name: 'Tay' })).key;
  const one = { name: 'Glacial Abyss', tier: '8-0', with: [[10250, 2]], maps: 22, ms: 2_640_000, cost: 120.5, profit: 310, lucky: 1, luckyFe: 90, unknown: false };
  const of = (v, name) => v.members.find((m) => m.name === name).setups;
  assert.deepEqual(of(await see(moose), 'Tay'), [], 'none yet');
  await ask('POST', '/board', { season: 1701, setups: [one] }, moose);
  assert.deepEqual(of(await ask('POST', '/board', { season: 1701 }, tay), 'Moose'), [one]);
  assert.deepEqual(of(await ask('POST', '/board', { season: 1701 }, moose), 'Moose'), [one], 'an app that says nothing about them changes nothing');
  assert.deepEqual(of(await ask('POST', '/board', { season: 1601 }, tay), 'Moose'), [], 'somebody in another season doesn\u2019t see them');
  await ask('POST', '/board', { season: 1801 }, moose);
  assert.deepEqual(of(await ask('POST', '/board', { season: 1801 }, tay), 'Moose'), [], 'and they don\u2019t come along to the next one');
  // Only what makes sense, and an app can rely on that.
  const odd = [{ ...one, maps: -3 }, { ...one, maps: 2.5 }, { ...one, name: '' }, { ...one, ms: 'long' }, { ...one, profit: null }, 7, null, { ...one, with: 'x', name: 'y'.repeat(200), extra: 'z', lucky: -1, unknown: 'yes', tier: 5 }, { ...one, with: [[1, 2], [3], 'x', [4, -1], [5.5, 1]] }];
  const kept = of(await ask('POST', '/board', { season: 1801, setups: odd }, moose), 'Moose');
  assert.deepEqual(kept, [{ ...one, name: 'y'.repeat(60), tier: '', with: [], lucky: 0 }, { ...one, with: [[1, 2]] }]);
  assert.equal(of(await ask('POST', '/board', { season: 1801, setups: Array(200).fill(one) }, moose), 'Moose').length, 40);
  assert.deepEqual(of(await ask('POST', '/board', { season: 1801, setups: [] }, moose), 'Moose'), []);
  await ask('POST', '/board', { season: 1801, setups: [one] }, moose);
  await ask('POST', '/board', { hidden: true, season: 1801, setups: [one] }, moose);
  assert.deepEqual(of(await see(tay), 'Moose'), []);
  assert.equal((await b.db.prepare("SELECT setups FROM members WHERE name = 'Moose' AND grp = (SELECT id FROM groups WHERE name = 'Maps')").first()).setups, null, 'hidden is erased');
  assert.deepEqual(of(await ask('POST', '/board', { season: 1801, setups: [one] }, moose), 'Moose'), [], 'staying hidden needs no reminder');
});

test('messages that cross never undo the hiding', async () => {
  const key = await start('Cross', 'Rico');
  const days = [{ day: today, fe: 50 }];
  for (let i = 0; i < 12; i++) {
    const more = { days, season: 1701, checks: [{ item: 1, price: 2, at: Date.now() }] };
    await ask('POST', '/board', { hidden: false, days }, key);
    await Promise.all([ask('POST', '/board', { ...more, playing: { map: 'x' } }, key), ask('POST', '/board', { hidden: true }, key), ask('POST', '/board', { ...more, playing: { map: 'y' } }, key)]);
    const v = await see(key), m = v.members[0];
    assert.deepEqual([m.hidden, m.days, m.playing, v.checks], [true, [], null, []]);
  }
});

test('nobody sees another group', async () => {
  const [one, two] = [await start('One', 'A'), await start('Other', 'B')];
  await ask('POST', '/builds', { name: 'Frost Spike', data: { pieces: [1] } }, one);
  const id = (await see(one)).members[0].builds[0].id;
  assert.equal((await ask('GET', `/builds/${id}`, undefined, two)).status, 404);
  assert.equal((await see(two)).members.length, 1);
  assert.deepEqual(await see('A'.repeat(32)), { status: 401, error: 'You\u2019re not in this group anymore.', gone: true });
  assert.equal((await see(undefined)).status, 401);
  assert.equal((await ask('DELETE', `/members/${(await see(one)).members[0].id}`, undefined, two)).members.length, 1);
  assert.equal((await see(one)).members.length, 1, 'taking someone out of another group does nothing');
});

test('builds are shared, copied, replaced and taken back', async () => {
  const key = await start('Builds', 'Moose');
  const { invite } = await see(key);
  const tay = (await ask('POST', '/join', { invite, name: 'Tay' })).key;
  const build = { name: 'Frost Spike', pieces: [['Gloves', { lines: ['+32% Evasion'] }]] };
  let v = await ask('POST', '/builds', { name: 'Frost Spike', hero: 'Gemma', data: build }, key);
  const id = v.members[0].builds[0].id;
  assert.deepEqual(await ask('GET', `/builds/${id}`, undefined, tay), { status: 200, name: 'Frost Spike', who: 'Moose', build });
  assert.equal((await ask('DELETE', `/builds/${id}`, undefined, tay)).members[0].builds.length, 1, 'only your own can be taken back');
  v = await ask('POST', '/builds', { name: 'Frost Spike', data: { ...build, better: true } }, key);
  assert.equal(v.members[0].builds.length, 1, 'the same name replaces it');
  for (let i = 0; i < 12; i++) v = await ask('POST', '/builds', { name: `B${i}`, data: build }, key);
  assert.equal(v.members[0].builds.length, 10, 'the oldest make room');
  assert.equal((await ask('POST', '/builds', { name: 'x', data: null }, key)).status, 400);
  assert.equal((await ask('POST', '/builds', { name: 'x', data: { big: 'y'.repeat(250_000) } }, key)).status, 413);
  v = await ask('DELETE', `/builds/${v.members[0].builds[0].id}`, undefined, key);
  assert.equal(v.members[0].builds.length, 9);
});

test('leaving erases you, and someone always looks after the group', async () => {
  const moose = await start('Leaving', 'Moose');
  const { invite } = await see(moose);
  const tay = (await ask('POST', '/join', { invite, name: 'Tay' })).key;
  const dan = (await ask('POST', '/join', { invite, name: 'Big Dan' })).key;
  await ask('POST', '/board', { days: [{ day: today, fe: 9 }] }, moose);
  await ask('POST', '/builds', { name: 'B', data: { a: 1 } }, moose);
  const id = (await see(moose)).members[0].id;
  assert.equal((await ask('DELETE', `/members/${id}`, undefined, tay)).status, 403);
  assert.equal((await ask('DELETE', '/me', undefined, moose)).status, 200);
  assert.equal((await see(moose)).status, 401);
  for (const t of ['days', 'builds']) assert.equal((await b.db.prepare(`SELECT COUNT(*) AS n FROM ${t} WHERE member = ?`).bind(id).first()).n, 0, t);
  let v = await see(tay);
  assert.deepEqual(v.members.map((m) => [m.name, m.maker]), [['Tay', true], ['Big Dan', false]]);

  // Taking someone out changes the invite they knew.
  const dans = v.members[1].id;
  v = await ask('DELETE', `/members/${dans}`, undefined, tay);
  assert.equal(v.members.length, 1);
  assert.notEqual(v.invite, invite);
  assert.equal((await see(dan)).status, 401);
  assert.equal((await ask('POST', '/join', { invite, name: 'Big Dan' })).status, 404);
  const fresh = (await ask('POST', '/invite', {}, tay)).invite;
  assert.notEqual(fresh, v.invite);
  assert.equal((await ask('DELETE', '/me', undefined, tay)).status, 200);
  assert.equal((await ask('POST', '/join', { invite: fresh, name: 'Late' })).status, 404, 'an empty group is gone');
});

test('nonsense gets a plain answer', async () => {
  assert.equal((await ask('POST', '/start', '{ not json')).status, 400);
  assert.equal((await ask('POST', '/start', '[]')).status, 400);
  assert.match((await ask('POST', '/start', { group: 'G' })).error, /Pick your name/);
  assert.match((await ask('POST', '/start', { group: 'G', name: '\u0000\u200b  ' })).error, /Pick your name/);
  assert.match((await ask('POST', '/start', { group: 'G', name: 'x'.repeat(25) })).error, /under 25/);
  assert.equal((await ask('POST', '/start', { group: 'G', name: 'x', junk: 'z'.repeat(400_000) })).status, 413);
  const key = await start('Odd', "Robert'); DROP TABLE members;--".slice(0, 24));
  assert.equal((await see(key)).members.length, 1);
  assert.equal((await ask('GET', '/board/../../etc', undefined, key)).status, 404);
  assert.equal((await ask('PATCH', '/board', undefined, key)).status, 404);
  const v = await ask('POST', '/board', { days: [{ day: today, fe: 'lots', lucky: 7 }, null, 7], playing: 'yes' }, key);
  assert.deepEqual({ ...v.members[0].days[0] }, { day: today, fe: 0, lucky: null, luckyFe: null });
  assert.equal((await ask('GET', '/')).hideout, 'friends');
});

test('someone who stopped playing isn\u2019t playing now', async () => {
  const key = await start('Now', 'Rico');
  const v = await ask('POST', '/board', { playing: { map: 'Voidlands', perHour: null } }, key);
  assert.deepEqual(v.members[0].playing, { map: 'Voidlands', perHour: null });
  await b.db.prepare('UPDATE members SET seen = seen - 400000 WHERE id = ?').bind(v.members[0].id).run();
  assert.equal((await see(key)).members[0].playing, null);
});

test('groups nobody opens anymore make room', async () => {
  const [old, alone, both] = [await start('Old', 'Ghost'), await start('Alone', 'One'), await start('Both', 'One')];
  await ask('POST', '/join', { invite: (await see(both)).invite, name: 'Two' });
  await b.db.prepare("UPDATE groups SET used = 0 WHERE name = 'Old'").run();
  await b.db.prepare("UPDATE groups SET used = used - 50 * 86400000 WHERE name IN ('Alone', 'Both')").run();
  await start('New', 'Someone');
  assert.deepEqual([(await see(old)).status, (await see(alone)).status, (await see(both)).status], [401, 401, 200]);
  await ask('POST', '/board', {}, both);
  const { used } = await b.db.prepare("SELECT used FROM groups WHERE name = 'Both'").first();
  assert.ok(Date.now() - used < 60_000, 'looking keeps a group');
});

test('strangers can\u2019t fill it up', async () => {
  const other = await board();
  const say = async (path, body) => { const r = await fetch(other.url + path, { method: 'POST', body: JSON.stringify(body) }); return { status: r.status, ...(await r.json()) }; };
  try {
    const starts = [];
    for (let i = 0; i < 41; i++) starts.push((await say('/start', { group: `G${i}`, name: 'One' })).status);
    assert.deepEqual([starts.slice(0, 40).every((x) => x === 200), starts[40]], [true, 503]);
    const invites = (await other.db.prepare('SELECT invite FROM groups').all()).results.map((g) => g.invite);
    let joined = 0, last;
    for (const [i, invite] of invites.entries()) for (let n = 0; n < 3 && last?.status !== 503; n++) { last = await say('/join', { invite, name: `N${i}-${n}` }); if (last.key) joined++; }
    assert.deepEqual([joined, last.status, last.error], [80, 503, 'The friends board is full right now.'], '120 people in all');
  } finally { await other.stop(); }
});

test('trying invites fast is stopped', async () => {
  const slow = await board(0, true);
  try {
    let last;
    for (let i = 0; i < 25 && last !== 429; i++) last = (await fetch(`${slow.url}/join`, { method: 'POST', body: JSON.stringify({ invite: 'AAAA-BBBB-CCCC', name: 'x' }) })).status;
    assert.equal(last, 429);
  } finally { await slow.stop(); }
});
