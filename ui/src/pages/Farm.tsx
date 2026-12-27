import { useEffect, useState } from 'preact/hooks';
import { call } from '../bridge';
import { Do } from '../parts';
import { act, farm, friends, nightsChanged, now, status } from '../store';
import type { Farm as FarmState, Low, Named, Night, Run, Session } from '../types';
import { about, count, fe, gain, kind, some, spell, timer, tone, tonight } from '../words';
import { Mini } from './Mini';

/** Time that has gone by since the engine last told us. */
export const since = (f: FarmState): number => (f.session?.counting ? Math.max(0, now.value - f.at) : 0);

export function lowText(l: Low): string {
  return `${kind(l.kind, l.left, l.name)} left. ${l.maps < 1 ? 'Not enough for another map.' : `That\u2019s ${l.maps === l.left ? 'about ' : 'enough for about '}${some(l.maps, 'map')}.`}`;
}

/** What to say when nothing is being counted, or null when all is well. */
export function trouble(): { text: string; link?: string } | null {
  const s = status.value;
  if (!s) return null;
  if (s.state === 'no-game') return { text: 'Hideout can\u2019t find the game.', link: 'Show it where' };
  if (s.state === 'log-off') return { text: 'Enable Log is off in the game, so nothing is being counted.', link: 'How to turn it on' };
  if (s.state === 'sort-bag') return { text: 'Log in again in the game, or sort your bag once. Until then the first pickup of things you already had isn\u2019t counted.' };
  return null;
}

export function Warning() {
  const t = trouble();
  if (!t) return null;
  return <p class="note" role="status">{t.text}{t.link && <> <a href="#/setup">{t.link}</a></>}</p>;
}

export function RunTable({ runs, tick = 0, forget }: { runs: Run[]; tick?: number; forget?: (id: number) => Promise<unknown> }) {
  return (
    <div class="wide">
      <table class="roomy">
        <thead><tr><th class="l" scope="col">Map</th><th scope="col">Time</th><th scope="col">Cost</th><th scope="col">Loot</th><th scope="col">Profit</th><th class="l gap" scope="col">Best drop</th>{forget && <th><span class="unseen">Remove</span></th>}</tr></thead>
        <tbody>
          {runs.map((r) => {
            const lucky = r.best?.lucky;
            return (
              <tr key={r.id}>
                <th class="l" scope="row">{r.name}{r.tier && <span class="dust" style={{ fontWeight: 400 }}> {r.tier}</span>}{r.now && ', now'}</th>
                <td>{timer(r.time + (r.inside ? tick : 0))}</td>
                <td class="cost">{r.costUnknown ? <span title="Nobody has a price for some of what this map cost">{r.cost > 0 ? `${fe(r.cost)} + ?` : '?'}<span class="unseen"> not all of it has a price</span></span> : fe(r.cost)}</td>
                <td>{fe(r.loot)}</td>
                <td class={`bold ${lucky ? 'look' : tone(r.profit)}`}>{gain(r.profit)}</td>
                <td class={`l gap ${lucky ? 'look bold' : ''}`}>
                  {r.best ? `${r.best.name}${lucky ? ', lucky drop' : r.best.n > 1 ? `, ${count(r.best.n)}` : ''}` : <span class="dust">{r.unpriced ? 'Nothing with a price' : 'Nothing yet'}</span>}
                  {r.deaths > 0 && <span class="cost" style={{ fontWeight: 400 }}>{`, died ${r.deaths === 1 ? 'once' : some(r.deaths, 'time')}`}</span>}
                </td>
                {forget && <td><span class="late"><Do class="small" go={() => forget(r.id)} aria-label={`Don\u2019t count ${r.name}, ${timer(r.time)}`}>Don’t count</Do></span></td>}
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}

function Numbers({ s, tick }: { s: Session; tick: number }) {
  const lucky = s.lucky.length;
  return (
    <div class="pair">
      <div>
        <p class={`big ${tone(s.profit)}`}>{gain(s.profit)} FE</p>
        <p class="under">after map costs, in {spell(s.elapsed + tick)}{s.paused ? ', paused' : s.idle ? ', on a break' : ''}</p>
      </div>
      <div class="lines">
        <p><span>An hour, counting town</span><span class="n">{s.perHour === null ? 'Not yet' : fe(s.perHour)}</span></p>
        {lucky > 0 && s.perHourPlain !== null && <p><span>An hour without your {lucky === 1 ? 'lucky drop' : `${lucky} lucky drops`}</span><span class="n">{fe(s.perHourPlain)}</span></p>}
        <p><span>Maps{s.avgMap ? `, ${about(s.avgMap)} each` : ''}</span><span class="n">{count(s.maps)}</span></p>
      </div>
    </div>
  );
}

const listed = (all: Named[]) => `${all.slice(0, 6).map((u) => `${u.name}${u.n > 1 ? `, ${count(u.n)}` : ''}`).join('; ')}${all.length > 6 ? `; and ${all.length - 6} more` : ''}`;

/** The price site has nothing for this season yet. */
export const seasonIsNew = (): boolean => { const p = status.value?.prices; return !!p?.at && p.count === 0 && !p.error; };

/** You're in a group, so a price check is everybody's. */
export const together = (): boolean => !!friends.value && friends.value.group !== null;

/** What it takes for a price check to reach Hideout. */
export const unheard = (): string => (status.value?.whole ? '' : ' That works once you\u2019ve logged in with Enable Log on.');

export function NewSeason() {
  return <p class="note">The season just started and nobody has prices yet. Click an item in your bag in the game and press Price Check: that counts right away{together() && ', for your whole group'}.{unheard()}</p>;
}

/** What the totals leave out. Missing costs come first: they make a night look better than it was. */
function LeftOut({ f }: { f: FarmState }) {
  const p = status.value?.prices;
  if (seasonIsNew()) return <NewSeason />;
  if (p && p.count === 0) return <p class="note">No prices yet, so only Flame Elementium counts. {p.error ? 'It keeps trying.' : 'They\u2019re on their way.'}</p>;
  return (
    <>
      {!!f.costUnknown?.length && <p class="note">The profit is too high: nobody has a price for some of what your maps cost. {listed(f.costUnknown)}.</p>}
      {!!f.unpriced?.length && <p class="dust">Not in the total, because nobody has a price for {f.unpriced.length === 1 ? 'it' : 'them'}: {listed(f.unpriced)}.</p>}
    </>
  );
}

function Empty() {
  const [last, setLast] = useState<Night | null>(null);
  useEffect(() => { void call<Night[]>('nights').then((n) => setLast(n[0] ?? null)); }, [nightsChanged.value]);
  const s = status.value;
  return (
    <>
      <h1>No maps yet</h1>
      <Warning />
      <p style={{ fontSize: '1.15rem', maxWidth: '38rem' }}>
        {s?.state === 'closed' ? 'Start the game. Your maps show up here by themselves, and so does what you pick up in the story.' : 'Open a map in the game, or play the story. It shows up here by itself.'}
      </p>
      {last && (
        <div class="lines" style={{ maxWidth: '34rem' }}>
          <p><span>Last time, in {some(last.maps, 'map')}</span><span class={`n ${tone(last.profit)}`}>{gain(last.profit)} FE</span></p>
          {last.per_hour !== null && <p><span>An hour, counting town</span><span class="n">{fe(last.per_hour)}</span></p>}
        </div>
      )}
      {last && <div class="row"><a href="#/nights">See your other nights</a></div>}
      <div class="set"><Mini /></div>
    </>
  );
}

export function Farm() {
  const [all, setAll] = useState(false);
  const f = farm.value;
  if (!f) return null;
  const s = f.session;
  if (!s) return <Empty />;
  const tick = since(f);
  const shown = all ? s.runs : s.runs.slice(0, 6);
  return (
    <>
      <div class="spread">
        <h1>{tonight(s.start)}</h1>
        <div class="row">
          <Do class="main" go={() => act(s.paused ? 'farm.resume' : 'farm.pause', {}, 'farm')}>{s.paused ? 'Carry on' : 'Pause'}</Do>
          <Do go={() => act('farm.end', {}, 'farm')}>End session</Do>
        </div>
      </div>
      <Warning />
      <Numbers s={s} tick={tick} />
      <RunTable runs={shown} tick={tick} forget={all ? (id) => act('farm.forget', { id }, 'farm') : undefined} />
      <div class="row" style={{ gap: '.8rem 1.1rem' }}>
        {f.low?.map((l) => <p key={l.name} class="note">{lowText(l)}</p>)}
        {s.runs.length > 6 && <button type="button" onClick={() => setAll(!all)}>{all ? 'Show the last 6' : `Show all ${count(s.runs.length)} maps`}</button>}
        <a href="#/nights">Compare with another night</a>
      </div>
      <LeftOut f={f} />
      <div class="set"><Mini /></div>
    </>
  );
}
