/**
 * The friends board: small groups who know each other. A group is behind an invite nobody can guess, and each member
 * has a key only their app knows. The server keeps a fingerprint of that key, never the key.
 *
 * @typedef {{ DB: import('@cloudflare/workers-types').D1Database, SLOW?: import('@cloudflare/workers-types').RateLimit }} Env
 */

/** Anyone who has the app can find this board. It's for a few groups of friends, and has to stay free. */
const MOST_GROUPS = 40;
const MOST_PEOPLE = 120;
const MOST_MEMBERS = 40;
const MOST_BUILDS = 10;
const MOST_DAYS = 14;
const MOST_CHECKS = 300;
const MOST_SETUPS = 40;
const MOST_BODY = 300_000;
const MOST_BUILD = 200_000;
const DAY_MS = 86_400_000;
/** A group nobody has opened for this long is gone, and one that nobody ever joined goes sooner. */
const FORGET_MS = 180 * DAY_MS;
const FORGET_ALONE_MS = 45 * DAY_MS;
/** A price check older than this says nothing anymore. */
const CHECK_MS = 14 * DAY_MS;
/** The app says what you're playing every two minutes. Quiet for longer than this, you've stopped. */
const PLAYING_MS = 6 * 60_000;
/** Letters and digits that can't be mistaken for each other when read out loud. */
const LETTERS = 'ABCDEFGHJKMNPQRSTVWXYZ23456789';

/** Something the person asking should read. `gone`: their place in the group doesn't exist anymore. */
class No extends Error {
  constructor(status, message, gone = false) { super(message); this.status = status; this.gone = gone; }
}

const reply = (status, value) => new Response(JSON.stringify(value), { status, headers: { 'content-type': 'application/json', 'cache-control': 'no-store', 'x-content-type-options': 'nosniff' } });

function random(length) {
  let out = '';
  while (out.length < length) {
    // Only values that map evenly onto the letters, so every one is as likely.
    for (const b of crypto.getRandomValues(new Uint8Array(length * 2))) {
      if (b < 256 - (256 % LETTERS.length) && out.length < length) out += LETTERS[b % LETTERS.length];
    }
  }
  return out;
}

const invite = () => random(12).replace(/(.{4})(?=.)/g, '$1-');

async function fingerprint(key) {
  const bytes = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(key));
  return [...new Uint8Array(bytes)].map((b) => b.toString(16).padStart(2, '0')).join('');
}

/** A name as people type it: one line, no odd characters, not too long. */
function named(value, what, most = 24) {
  const s = typeof value === 'string' ? value.normalize('NFC').replace(/[\p{C}\p{Zl}\p{Zp}]/gu, '').replace(/\s+/g, ' ').trim() : '';
  if (!s) throw new No(400, `Pick ${what}.`);
  if ([...s].length > most) throw new No(400, `Keep ${what} under ${most + 1} letters.`);
  return s;
}

const short = (value, most) => (typeof value === 'string' ? [...value.replace(/[\p{C}]/gu, ' ').trim()].slice(0, most).join('') : '');
const number = (value, most) => (Number.isFinite(value) ? Math.max(-most, Math.min(most, value)) : 0);

async function read(request) {
  const said = Number(request.headers.get('content-length') ?? 0);
  if (said > MOST_BODY) throw new No(413, 'That is too big to share.');
  // The length can be left out or lie: count while reading.
  const parts = [];
  let size = 0;
  for await (const part of request.body ?? []) {
    size += part.byteLength;
    if (size > MOST_BODY) throw new No(413, 'That is too big to share.');
    parts.push(part);
  }
  const text = await new Blob(parts).text();
  try {
    const value = text ? JSON.parse(text) : {};
    if (value && typeof value === 'object' && !Array.isArray(value)) return value;
  } catch { /* said below */ }
  throw new No(400, 'That message could not be read.');
}

async function who(request, db) {
  const key = /^Bearer ([A-Z0-9]{32})$/.exec(request.headers.get('authorization') ?? '')?.[1];
  const me = key && (await db.prepare('SELECT * FROM members WHERE key = ?').bind(await fingerprint(key)).first());
  if (!me) throw new No(401, 'You\u2019re not in this group anymore.', true);
  return me;
}

const FULL = 'The friends board is full right now.';

async function addMember(db, group, name, maker, now) {
  const { n } = await db.prepare('SELECT COUNT(*) AS n FROM members').first();
  if (n >= MOST_PEOPLE) throw new No(503, FULL);
  const id = random(12), key = random(32);
  const row = db.prepare('INSERT INTO members (id, grp, name, key, maker, hidden, joined, seen) VALUES (?, ?, ?, ?, ?, 0, ?, ?)').bind(id, group, name, await fingerprint(key), maker ? 1 : 0, now, now);
  return { key, row };
}

async function start(db, body, now) {
  const group = named(body.group, 'a name for the group', 30), name = named(body.name, 'your name');
  await db.prepare('DELETE FROM groups WHERE used < ?1 OR (used < ?2 AND (SELECT COUNT(*) FROM members WHERE grp = groups.id) < 2)').bind(now - FORGET_MS, now - FORGET_ALONE_MS).run();
  const { n } = await db.prepare('SELECT COUNT(*) AS n FROM groups').first();
  if (n >= MOST_GROUPS) throw new No(503, FULL);
  const id = random(12);
  const { key, row } = await addMember(db, id, name, true, now);
  await db.batch([db.prepare('INSERT INTO groups (id, name, invite, made, used) VALUES (?, ?, ?, ?, ?)').bind(id, group, invite(), now, now), row]);
  return { key };
}

async function join(db, body, now) {
  const name = named(body.name, 'your name');
  const code = String(body.invite ?? '').toUpperCase().replace(/[^A-Z0-9]/g, '').replace(/(.{4})(?=.)/g, '$1-');
  const group = await db.prepare('SELECT id FROM groups WHERE invite = ?').bind(code).first();
  if (!group) throw new No(404, 'That invite doesn\u2019t work. Ask your friend for a new one.');
  const { results } = await db.prepare('SELECT name FROM members WHERE grp = ?').bind(group.id).all();
  if (results.length >= MOST_MEMBERS) throw new No(409, 'This group is full.');
  if (results.some((m) => m.name.toLowerCase() === name.toLowerCase())) throw new No(409, 'Someone in this group already uses that name.');
  const { key, row } = await addMember(db, group.id, name, false, now);
  await row.run();
  return { key };
}

const date = (ms) => new Date(ms).toISOString().slice(0, 10);
/** Which season somebody plays in, by the game's own number, when they said so. Each has an auction house of its own. */
const seasoned = (body) => (Number.isInteger(body.season) && body.season > 0 && body.season < 1e6 ? body.season : null);

/** A map somebody runs, with what it's opened with, and what all of those made. Null when it makes no sense. */
function setup(s) {
  const whole = (n, most) => Number.isInteger(n) && n > 0 && n < most;
  const name = short(s?.name, 60);
  if (!name || !whole(s.maps, 1e6) || !whole(s.ms, 1e12) || ![s.cost, s.profit].every(Number.isFinite)) return null;
  const items = (Array.isArray(s.with) ? s.with : []).filter((w) => Array.isArray(w) && whole(w[0], 1e12) && whole(w[1], 1e6)).slice(0, 12).map(([item, n]) => [item, n]);
  return { name, tier: short(s.tier, 12), with: items, maps: s.maps, ms: s.ms, cost: number(s.cost, 1e9), profit: number(s.profit, 1e9), lucky: whole(s.lucky, 1e6) ? s.lucky : 0, luckyFe: number(s.luckyFe, 1e9), unknown: s.unknown === true };
}

/**
 * Takes what a member's app tells about them. A hidden member's numbers are erased, not just left out. Two messages may
 * cross on the way: each step goes by what the database says at that moment, so an older one never undoes the hiding.
 */
async function tell(db, me, body, now) {
  const [first, last] = [date(now - MOST_DAYS * DAY_MS), date(now + 2 * DAY_MS)];
  const days = (Array.isArray(body.days) ? body.days : []).slice(0, MOST_DAYS).filter((d) => /^\d{4}-\d\d-\d\d$/.test(d?.day) && d.day >= first && d.day <= last);
  const work = [];
  if (typeof body.hidden === 'boolean') {
    work.push(db.prepare('UPDATE members SET hidden = ? WHERE id = ?').bind(body.hidden ? 1 : 0, me.id));
    if (body.hidden) work.push(db.prepare('UPDATE members SET setups = NULL WHERE id = ?').bind(me.id), db.prepare('DELETE FROM days WHERE member = ?').bind(me.id), db.prepare('DELETE FROM checks WHERE member = ?').bind(me.id));
  }
  if (days.length) work.push(db.prepare('DELETE FROM days WHERE member = ? AND day < ?').bind(me.id, first));
  for (const d of days) {
    const lucky = short(d.lucky, 60) || null;
    work.push(db.prepare('INSERT INTO days SELECT id, ?2, ?3, ?4, ?5 FROM members WHERE id = ?1 AND hidden = 0 ON CONFLICT (member, day) DO UPDATE SET fe = ?3, lucky = ?4, lucky_fe = ?5').bind(me.id, d.day, number(d.fe, 1e9), lucky, lucky && number(d.luckyFe, 1e9)));
  }
  const season = seasoned(body);
  if (season) {
    work.push(db.prepare('UPDATE members SET season = ?1 WHERE id = ?2 AND season IS NOT ?1').bind(season, me.id));
    if (Array.isArray(body.setups)) {
      const list = body.setups.map(setup).filter(Boolean).slice(0, MOST_SETUPS);
      work.push(db.prepare('UPDATE members SET setups = CASE hidden WHEN 0 THEN ?1 END WHERE id = ?2').bind(list.length ? JSON.stringify({ season, list }) : null, me.id));
    }
    const fine = (c) => Number.isInteger(c?.item) && c.item > 0 && Number.isFinite(c.price) && c.price > 0 && c.price < 1e9 && Number.isInteger(c.at) && c.at > now - CHECK_MS && c.at < now + DAY_MS;
    const checks = (Array.isArray(body.checks) ? body.checks : []).filter(fine).slice(0, MOST_CHECKS);
    if (checks.length) {
      work.push(db.prepare('DELETE FROM checks WHERE grp = ? AND at < ?').bind(me.grp, now - CHECK_MS));
      // The newest check of an item counts, whoever did it. A clock that's ahead doesn't make one newer than now.
      work.push(db.prepare(`INSERT INTO checks (grp, season, item, member, price, at)
        SELECT m.grp, ?2, c.value ->> 'item', m.id, c.value ->> 'price', MIN(c.value ->> 'at', ?4) FROM members m, json_each(?3) c WHERE m.id = ?1 AND m.hidden = 0
        ON CONFLICT (grp, season, item) DO UPDATE SET member = excluded.member, price = excluded.price, at = excluded.at WHERE excluded.at > checks.at`).bind(me.id, season, JSON.stringify(checks), now));
    }
  }
  const p = body.playing;
  const playing = p && typeof p === 'object' ? JSON.stringify({ map: short(p.map, 40), perHour: Number.isFinite(p.perHour) ? number(p.perHour, 1e9) : null }) : null;
  work.push(db.prepare('UPDATE members SET playing = CASE hidden WHEN 0 THEN ?1 END, seen = ?2 WHERE id = ?3').bind(playing, now, me.id));
  work.push(db.prepare('UPDATE groups SET used = ?1 WHERE id = ?2 AND used < ?1 - ?3').bind(now, me.grp, DAY_MS));
  await db.batch(work);
}

async function board(db, me, now) {
  const [group, members, days, builds, checks] = await db.batch([
    db.prepare('SELECT name, invite FROM groups WHERE id = ?').bind(me.grp),
    db.prepare('SELECT id, name, maker, hidden, playing, seen, setups FROM members WHERE grp = ? ORDER BY joined').bind(me.grp),
    db.prepare('SELECT d.* FROM days d JOIN members m ON m.id = d.member WHERE m.grp = ? AND m.hidden = 0').bind(me.grp),
    db.prepare('SELECT b.id, b.member, b.name, b.hero, b.made FROM builds b JOIN members m ON m.id = b.member WHERE m.grp = ? ORDER BY b.made DESC').bind(me.grp),
    db.prepare('SELECT item, price, at, member AS who FROM checks WHERE grp = ? AND season = ? ORDER BY at DESC LIMIT 500').bind(me.grp, me.season ?? 0),
  ]);
  // Each league has its own prices, so what a map makes in another one says nothing here.
  const setups = (m) => { const s = m.hidden || !m.setups ? null : JSON.parse(m.setups); return s && s.season === me.season ? s.list : []; };
  const of = (rows, id) => rows.results.filter((r) => r.member === id);
  return {
    group: group.results[0].name,
    invite: group.results[0].invite,
    members: members.results.map((m) => ({
      id: m.id, name: m.name, me: m.id === me.id, maker: !!m.maker, hidden: !!m.hidden, playing: m.playing && now - m.seen < PLAYING_MS ? JSON.parse(m.playing) : null,
      days: of(days, m.id).map((d) => ({ day: d.day, fe: d.fe, lucky: d.lucky, luckyFe: d.lucky_fe })),
      builds: of(builds, m.id).map((b) => ({ id: b.id, name: b.name, hero: b.hero, made: b.made })),
      setups: setups(m),
    })),
    checks: checks.results,
  };
}

async function leave(db, member) {
  await db.prepare('DELETE FROM members WHERE id = ?').bind(member.id).run();
  const next = await db.prepare('SELECT id, maker FROM members WHERE grp = ? ORDER BY maker DESC, joined LIMIT 1').bind(member.grp).first();
  if (!next) await db.prepare('DELETE FROM groups WHERE id = ?').bind(member.grp).run();
  // Someone always looks after the group: the one who has been in it the longest.
  else if (!next.maker) await db.prepare('UPDATE members SET maker = 1 WHERE id = ?').bind(next.id).run();
}

async function share(db, me, body, now) {
  const name = named(body.name, 'a name for the build', 60);
  const data = JSON.stringify(body.data ?? null);
  if (!body.data || typeof body.data !== 'object') throw new No(400, 'There is nothing in that build.');
  if (data.length > MOST_BUILD) throw new No(413, 'That build is too big to share.');
  const { results } = await db.prepare('SELECT id, name FROM builds WHERE member = ? ORDER BY made').bind(me.id).all();
  // Shared again under the same name, it takes the old one's place.
  const gone = results.filter((b) => b.name === name);
  if (results.length - gone.length >= MOST_BUILDS) gone.push(results[0]);
  const id = random(12);
  await db.batch([...gone.map((b) => db.prepare('DELETE FROM builds WHERE id = ?').bind(b.id)), db.prepare('INSERT INTO builds VALUES (?, ?, ?, ?, ?, ?)').bind(id, me.id, name, short(body.hero, 60), data, now)]);
}

async function answer(request, env) {
  const db = env.DB, now = Date.now(), url = new URL(request.url);
  const [, what = '', id = ''] = url.pathname.split('/');
  const route = `${request.method} /${what}${id ? '/*' : ''}`;
  if (route === 'GET /') return { hideout: 'friends' };
  // Making and joining groups needs no key, so nobody gets to try it fast.
  if ((route === 'POST /start' || route === 'POST /join') && env.SLOW && !(await env.SLOW.limit({ key: request.headers.get('cf-connecting-ip') ?? '' })).success) {
    throw new No(429, 'Tried too often. It works again in a minute.');
  }
  if (route === 'POST /start') return start(db, await read(request), now);
  if (route === 'POST /join') return join(db, await read(request), now);

  const me = await who(request, db);
  switch (route) {
    case 'GET /board': return board(db, me, now);
    case 'POST /board': {
      const body = await read(request);
      await tell(db, me, body, now);
      return board(db, { ...me, season: seasoned(body) ?? me.season }, now);
    }
    case 'POST /builds': await share(db, me, await read(request), now); return board(db, me, now);
    case 'GET /builds/*': {
      const b = await db.prepare('SELECT b.data, b.name, m.name AS who FROM builds b JOIN members m ON m.id = b.member WHERE b.id = ? AND m.grp = ?').bind(id, me.grp).first();
      if (!b) throw new No(404, 'That build isn\u2019t shared anymore.');
      return { name: b.name, who: b.who, build: JSON.parse(b.data) };
    }
    case 'DELETE /builds/*': await db.prepare('DELETE FROM builds WHERE id = ? AND member = ?').bind(id, me.id).run(); return board(db, me, now);
    case 'DELETE /me': await leave(db, me); return {};
    case 'DELETE /members/*': {
      if (!me.maker) throw new No(403, 'Only the one who looks after the group can do that.');
      const other = await db.prepare('SELECT * FROM members WHERE id = ? AND grp = ?').bind(id, me.grp).first();
      if (other && other.id !== me.id) {
        await leave(db, other);
        // Whoever was taken out may still know the invite.
        await db.prepare('UPDATE groups SET invite = ? WHERE id = ?').bind(invite(), me.grp).run();
      }
      return board(db, me, now);
    }
    case 'POST /invite': {
      if (!me.maker) throw new No(403, 'Only the one who looks after the group can do that.');
      await db.prepare('UPDATE groups SET invite = ? WHERE id = ?').bind(invite(), me.grp).run();
      return board(db, me, now);
    }
    default: throw new No(404, 'There is nothing here.');
  }
}

export default {
  /** @param {Request} request @param {Env} env */
  async fetch(request, env) {
    try {
      return reply(200, await answer(request, env));
    } catch (e) {
      if (e instanceof No) return reply(e.status, { error: e.message, gone: e.gone || undefined });
      // What went wrong, without who asked or what they sent.
      console.error(JSON.stringify({ problem: String(e?.message ?? e), route: new URL(request.url).pathname.split('/')[1] }));
      return reply(500, { error: 'The friends board had a problem. Try again in a minute.' });
    }
  },
};
