import type { ComponentChildren } from 'preact';
import { useEffect, useState } from 'preact/hooks';
import { Dialog, Do, Sure } from '../parts';
import { act, builds, friends, now, settings } from '../store';
import type { Friend, FriendDay, Group } from '../types';
import { ago, each, keys, some, tight, tonight, whole } from '../words';

const todo = (cmd: string, args: object = {}) => act(cmd, args, 'friends');

const date = (day: string) => { const [y, m, d] = day.split('-').map(Number); return new Date(y, m - 1, d); };
const weekday = (day: string, how: 'short' | 'long') => date(day).toLocaleDateString('en-US', { weekday: how });

/** A chalk circle around a number that had luck in it. */
function Circled({ children }: { children: ComponentChildren }) {
  return (
    <span class="circled look bold">{children}
      <svg viewBox="0 0 72 46" preserveAspectRatio="none" fill="none" stroke="var(--look)" stroke-width="3" stroke-linecap="round" aria-hidden="true"><path vector-effect="non-scaling-stroke" d="M60 9 C40 -2 8 4 5 22 C3 40 38 46 56 38 C74 29 70 10 46 5" /></svg>
      <span class="unseen">, with a lucky drop</span>
    </span>
  );
}

/** The days before the last three make room when there is little. */
const early = (i: number, all: number) => (i < all - 3 ? 'early' : '');

function Cell({ d, last, class: cls }: { d: FriendDay | null; last: boolean; class: string }) {
  if (!d) return <td class={cls} />;
  return <td class={`${cls} ${last && !d.lucky ? (d.fe < 0 ? 'cost bold' : 'gain bold') : ''}`}>{d.lucky ? <Circled>{tight(d.fe)}</Circled> : tight(d.fe)}</td>;
}

function Row({ m, days }: { m: Friend; days: number }) {
  return (
    <tr>
      <th class="l bold" scope="row">{m.name}{m.me && <span class="dust"> (you)</span>}</th>
      {m.hidden ? <td class="l dust" colSpan={days + 1}>{m.me ? 'Hidden. Your friends don\u2019t see your numbers or price checks' : 'Hidden'}</td> : (
        <>{m.cells.map((d, i) => <Cell key={i} d={d} last={i === m.cells.length - 1} class={early(i, days)} />)}<td class="total">{m.week === null ? '' : whole(m.week)}</td></>
      )}
    </tr>
  );
}

function Invite({ g, close }: { g: Group; close: () => void }) {
  const [copied, setCopied] = useState(false);
  return (
    <Dialog title="Invite a friend" close={close}>
      <p>Send them this. In their Hideout they open Friends and paste it under “Join your friends”.</p>
      <p class="invite">{g.invite}</p>
      <div class="row">
        <Do class="main" go={async () => { await navigator.clipboard.writeText(g.invite); setCopied(true); }}>{copied ? 'Copied' : 'Copy the invite'}</Do>
        {g.members.find((m) => m.me)?.maker && <Sure ask="The old invite stops working." yes="Make a new one" go={async () => { await todo('friends.invite'); setCopied(false); }}>Make a new invite</Sure>}
      </div>
      <p class="dust">Anyone who has it can join and see the board, so send it to people you know.</p>
    </Dialog>
  );
}

function Everyone({ g, close }: { g: Group; close: () => void }) {
  const maker = g.members.find((m) => m.me)?.maker;
  return (
    <Dialog title={g.group} close={close}>
      <div class="lines">
        {g.members.map((m) => (
          <div key={m.id} style={{ alignItems: 'center', minHeight: '3rem' }}>
            <span><span class="bold">{m.name}</span>{m.me && ' (you)'}{m.maker && <span class="dust">, looks after the group</span>}</span>
            {maker && !m.me && <Sure small ask={`Take out ${m.name}?`} yes="Take out" go={() => todo('friends.remove', { id: m.id })}>Take out</Sure>}
          </div>
        ))}
      </div>
      {maker && <p class="dust">Taking someone out also changes the invite, so they can’t come back with the old one.</p>}
      <div class="row"><Sure ask="Leave, and erase everything you shared?" yes="Leave" go={() => todo('friends.leave')}>Leave this group</Sure></div>
    </Dialog>
  );
}

export function ShareBuild({ first, close }: { first?: string; close: () => void }) {
  const f = friends.value, list = (builds.value?.list ?? []).filter((b) => b.pieces > 0);
  const mine = f?.mine ?? 0;
  const [from, setFrom] = useState(first && list.some((b) => b.id === first) ? first : mine ? 'mine' : list[0]?.id ?? '');
  const [typed, setTyped] = useState<string | null>(null);
  const name = typed ?? list.find((b) => b.id === from)?.name ?? '';
  if (!from) return <Dialog title="Share a build" close={close}><p>There’s nothing to share yet. In the game, point at your own gear and press {keys(settings.value?.keys.savePiece ?? '')}, or copy a build on the Builds page.</p></Dialog>;
  return (
    <Dialog title="Share a build" close={close}>
      <div class="col" role="group" aria-label="What to share">
        {mine > 0 && <button type="button" aria-pressed={from === 'mine'} onClick={() => { setFrom('mine'); setTyped(null); }}>Your own gear, {some(mine, 'piece')}</button>}
        {list.map((b) => <button key={b.id} type="button" aria-pressed={from === b.id} onClick={() => { setFrom(b.id); setTyped(null); }} style={{ whiteSpace: 'normal' }}>{b.name}, {some(b.pieces, 'piece')}</button>)}
      </div>
      <input type="text" aria-label="Name your friends see" placeholder="Name it, like Frost Spike" maxLength={60} value={name} onInput={(e) => setTyped(e.currentTarget.value)} />
      <div class="row"><Do class="main" disabled={!name.trim()} go={async () => { await todo('friends.share', { from, name }); close(); }}>Share it</Do></div>
      <p class="dust">Friends in your group get the gear lines. Pictures stay on this PC.</p>
    </Dialog>
  );
}

function Enter({ gone }: { gone: boolean }) {
  const [invite, setInvite] = useState('');
  const [group, setGroup] = useState('');
  const [name, setName] = useState('');
  const who = <input type="text" aria-label="Your name" placeholder="Your name, as your friends know you" maxLength={24} value={name} onInput={(e) => setName(e.currentTarget.value)} />;
  return (
    <>
      <h1>Friends</h1>
      {gone && <p class="note">You’re not in that group anymore. A friend can send you a new invite.</p>}
      <p style={{ fontSize: '1.1rem', maxWidth: '42rem' }}>See each other’s week and who’s playing right now, copy each other’s builds, and share the prices you check.</p>
      <div class="pair" style={{ alignItems: 'flex-start' }}>
        <section class="col">
          <h2>Join your friends</h2>
          <input type="text" aria-label="Invite" placeholder="Paste the invite" value={invite} onInput={(e) => setInvite(e.currentTarget.value)} />
          {who}
          <div class="row"><Do class="main" disabled={!invite.trim() || !name.trim()} go={() => todo('friends.join', { invite, name })}>Join</Do></div>
        </section>
        <section class="col">
          <h2>Start a group</h2>
          <input type="text" aria-label="Name of the group" placeholder="Name of the group" maxLength={30} value={group} onInput={(e) => setGroup(e.currentTarget.value)} />
          {who}
          <div class="row"><Do class="main" disabled={!group.trim() || !name.trim()} go={() => todo('friends.start', { group, name })}>Start it</Do></div>
        </section>
      </div>
      <p class="dust" style={{ maxWidth: '42rem' }}>Friends in the group see your name, the FE you make each day, your lucky drops, the map you’re in, the prices you check and the builds you share. Nobody can look without an invite, except the friend who runs the server. You can hide your numbers and your price checks at any time, and leaving erases everything you shared.</p>
    </>
  );
}

function Board({ g }: { g: Group }) {
  const [open, setOpen] = useState<'invite' | 'share' | 'everyone' | null>(null);
  const close = () => setOpen(null);
  const me = g.members.find((m) => m.me), last = g.days[g.days.length - 1];
  const when = (d: string) => (d === last ? tonight(Date.now()).toLowerCase() : `on ${weekday(d, 'long')}`);
  return (
    <>
      <div class="spread">
        <h1>This week’s FE</h1>
        <div class="row">
          <button type="button" onClick={() => setOpen('invite')}>Invite a friend</button>
          {me && <Do go={() => todo('friends.hide', { on: !me.hidden })}>{me.hidden ? 'Show my numbers' : 'Hide my numbers'}</Do>}
        </div>
      </div>
      {g.error && <p class="note" role="status">{g.error} What you see is {ago(now.value - g.at).replace('just now', 'a moment old')}.</p>}
      <div class="wide">
        <table class="week">
          <thead><tr><th class="l" scope="col">Friend</th>{g.days.map((d, i) => <th key={d} scope="col" class={early(i, g.days.length)}>{d === last ? tonight(Date.now()) : weekday(d, 'short')}</th>)}<th scope="col">Week</th></tr></thead>
          <tbody>{g.members.map((m) => <Row key={m.id} m={m} days={g.days.length} />)}</tbody>
        </table>
      </div>
      {g.lucky.length > 0 && <p class="look bold" style={{ marginTop: '-.5rem' }}>Circled means a lucky drop. {g.lucky.map((l) => `${l.me ? 'You' : l.name} found ${l.what} ${when(l.day)}, worth ${whole(l.fe)} FE.`).join(' ')}</p>}
      {g.members.length === 1 && <p>It’s only you so far. <button type="button" class="main small" onClick={() => setOpen('invite')}>Invite a friend</button></p>}
      <div class="pair" style={{ alignItems: 'flex-start' }}>
        <section>
          <div class="head"><h2>Playing now</h2></div>
          <div class="lines">
            {g.playing.map((p) => <div key={p.name}><span><b>{p.name}</b>, {p.map}</span><span>{p.perHour === null ? 'just started' : `${whole(p.perHour)} an hour`}</span></div>)}
            {g.playing.length === 0 && <p class="dust">None of your friends right now</p>}
          </div>
          <div class="head" style={{ marginTop: '1.6rem' }}><h2>Prices you checked</h2></div>
          <div class="lines">
            {g.checks.map((c) => <div key={c.id}><span><b>{c.me ? 'You' : c.who}</b>, {c.name}</span><span>{each(c.each)} FE, {ago(now.value - c.at)}</span></div>)}
            {g.checks.length === 0 && <p class="dust">Nobody checked a price yet. In the game, click an item in your bag and press Price Check: all of you have it then.</p>}
          </div>
        </section>
        <section>
          <div class="head"><h2>Builds you can copy</h2><button type="button" class="small" onClick={() => setOpen('share')}>Share a build</button></div>
          <div class="lines">
            {g.builds.map((b) => (
              <div key={b.id} style={{ alignItems: 'center' }}>
                <span><b>{b.mine ? 'You' : b.who}</b>, {b.name}</span>
                {b.mine ? <Do class="small" go={() => todo('friends.unshare', { id: b.id })}>Stop sharing</Do> : <Do class="main small" go={async () => { await todo('friends.copy', { id: b.id }); location.hash = '#/builds'; }}>Copy</Do>}
              </div>
            ))}
            {g.builds.length === 0 && <p class="dust">Nobody shared one yet</p>}
          </div>
        </section>
      </div>
      <p class="dust">You’re in {g.group}{g.members.length > 1 && `, ${g.members.length} of you`}. <button type="button" class="small" onClick={() => setOpen('everyone')}>See the group</button></p>
      {open === 'invite' && <Invite g={g} close={close} />}
      {open === 'share' && <ShareBuild close={close} />}
      {open === 'everyone' && <Everyone g={g} close={close} />}
    </>
  );
}

export function Friends() {
  useEffect(() => {
    // Your own row follows along while you play; the others are asked about once a minute.
    const look = (cmd: string) => void todo(cmd).catch(() => undefined);
    look('friends.look');
    let n = 0;
    const t = setInterval(() => look(++n % 12 ? 'friends' : 'friends.look'), 5000);
    return () => clearInterval(t);
  }, []);
  const f = friends.value;
  if (!f) return null;
  if (f.group !== null) return <Board g={f} />;
  if (!f.online) return <><h1>Friends</h1><p style={{ fontSize: '1.1rem', maxWidth: '42rem' }}>The friends board isn’t online yet. Once it is, you’ll see each other’s week here, who’s playing, builds you can copy and the prices you all check. Everything else in Hideout works without it.</p></>;
  return <Enter gone={f.gone} />;
}
