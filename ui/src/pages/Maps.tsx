import { useEffect, useState } from 'preact/hooks';
import { call } from '../bridge';
import { farm, friends, nightsChanged } from '../store';
import type { Maps as All, Setup } from '../types';
import { count, fe, gain, some, timer, tone } from '../words';

/** With fewer maps than this, one good or bad one says more than the setup does. The engine goes by the same. */
const ENOUGH = 20;

const listed = (names: string[]) => (names.length < 2 ? names.join('') : `${names.slice(0, -1).join(', ')} and ${names.at(-1)}`);

function Row({ s, best }: { s: Setup; best: boolean }) {
  return (
    <tr>
      <th class="l" scope="row">
        {s.name}{s.tier && <span class="dust" style={{ fontWeight: 400 }}> {s.tier}</span>}{best && <span class="look">, the best so far</span>}
        <span class="sub">{s.with.length ? `with ${s.with.map((w) => `${w.name}${w.n > 1 ? `, ${count(w.n)}` : ''}`).join('; ')}` : 'without compasses or probes'}</span>
        {s.who.length > 0 && <span class="sub">run by {listed(s.who)}</span>}
        {s.lucky > 0 && <span class="sub look">and {some(s.lucky, 'lucky drop')}, {fe(s.luckyFe)} FE, not counted here</span>}
      </th>
      <td>{s.enough ? count(s.maps) : <>{count(s.maps)}<span class="dust more"> of {ENOUGH}</span></>}</td>
      <td>{timer(s.time)}</td>
      <td class="cost">{s.unknown ? <span title="Nobody has a price for some of what these maps cost">{s.cost > 0 ? `${fe(s.cost)} + ?` : '?'}<span class="unseen"> not all of it has a price</span></span> : fe(s.cost)}</td>
      <td class={`bold ${tone(s.perMap)}`}>{gain(s.perMap)}</td>
      <td class="bold">{s.perMinute === null ? <span class="dust" style={{ fontWeight: 400 }}>Not yet</span> : fe(s.perMinute)}</td>
    </tr>
  );
}

export function Maps() {
  const [m, setM] = useState<All | null>(null);
  const [mine, setMine] = useState(false);
  const runs = farm.value?.session?.maps ?? 0, at = friends.value && 'at' in friends.value ? friends.value.at : 0;
  useEffect(() => { void call<All>('maps').then(setM); }, [runs, nightsChanged.value, at]);
  if (!m) return null;
  const others = !!m.all?.some((s) => s.who.some((w) => w !== 'you'));
  const all = others && !mine ? m.all! : m.mine;
  const good = all.filter((s) => s.enough), few = all.filter((s) => !s.enough);
  // One setup alone isn't better than anything, and neither is one with costs nobody knows.
  const best = good.length > 1 && !good[0].unknown ? good[0] : null;
  return (
    <>
      <div class="spread">
        <h1>Which maps pay best</h1>
        {others && <div class="row" role="group" aria-label="Whose maps">{([[false, 'With your friends'], [true, 'Only yours']] as const).map(([v, t]) => <button key={t} type="button" class="small" aria-pressed={mine === v} onClick={() => setMine(v)}>{t}</button>)}</div>}
      </div>
      <p style={{ maxWidth: '44rem' }}>Maps you open with the same beacon, compasses and probes are taken together, for this whole season, at today’s prices. Time is only the time inside.</p>
      {all.length === 0 ? <p class="dust">No maps yet. Every map you finish shows up here by itself.</p> : (
        <div class="wide">
          <table class="roomy setups">
            <thead><tr><th class="l" scope="col">Map</th><th scope="col">Maps</th><th scope="col">Time each</th><th scope="col">Cost each</th><th scope="col">FE a map</th><th scope="col">FE a minute</th></tr></thead>
            <tbody>
              {good.map((s) => <Row key={`${s.name}${s.tier}${s.with.map((w) => `${w.id}x${w.n}`)}`} s={s} best={s === best} />)}
              {few.length > 0 && <tr class="part"><th class="l" colSpan={6} scope="rowgroup">Fewer than {ENOUGH} maps, too few to say much</th></tr>}
              {few.map((s) => <Row key={`${s.name}${s.tier}${s.with.map((w) => `${w.id}x${w.n}`)}`} s={s} best={false} />)}
            </tbody>
          </table>
        </div>
      )}
      {!others && <p class="dust">{friends.value?.group ? 'Once your friends have run some, their maps count along here.' : <>In a group on the <a href="#/friends">Friends page</a>, your friends’ maps count along here.</>}</p>}
      <p class="dust">What many more people make: <a href="https://tlicompanion.com" target="_blank" rel="noreferrer">tlicompanion.com</a> and <a href="https://tlitoolkit.com" target="_blank" rel="noreferrer">tlitoolkit.com</a>.</p>
    </>
  );
}
