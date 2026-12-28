import { useEffect, useState } from 'preact/hooks';
import { call } from '../bridge';
import { Sure } from '../parts';
import { farm, nightsChanged } from '../store';
import type { Night, Run } from '../types';
import { count, fe, gain, night, spell, timer, tone, tonight } from '../words';
import { RunTable, since } from './Farm';

interface Side { name: string; profit: number; perHour: number | null; plain: number | null; minute: number | null; maps: number; elapsed: number }

const side = (n: Night): Side => ({ name: night(n.start), profit: n.profit, perHour: n.per_hour, plain: n.per_hour_plain, minute: n.per_minute, maps: n.maps, elapsed: n.elapsed_ms });

function current(): Side | null {
  const f = farm.value, s = f?.session;
  return f && s ? { name: tonight(s.start), profit: s.profit, perHour: s.perHour, plain: s.perHourPlain, minute: s.perMinute, maps: s.maps, elapsed: s.elapsed + since(f) } : null;
}

function Compare({ a, b }: { a: Side; b: Side }) {
  const rows: [string, (s: Side) => string][] = [
    ['FE after costs', (s) => gain(s.profit)],
    ['An hour, counting town', (s) => (s.perHour === null ? 'Too short to say' : fe(s.perHour))],
    ['An hour without lucky drops', (s) => (s.plain ?? s.perHour) === null ? 'Too short to say' : fe((s.plain ?? s.perHour)!)],
    ['A minute in maps', (s) => (s.minute === null ? 'Not known' : fe(s.minute))],
    ['Maps', (s) => count(s.maps)],
    ['Time played', (s) => timer(s.elapsed)],
    ['FE a map', (s) => (s.maps ? gain(s.profit / s.maps) : 'None')],
  ];
  return (
    <div class="wide">
      <table style={{ maxWidth: '46rem' }}>
        <thead><tr><th class="l"><span class="unseen">What</span></th><th scope="col">{a.name}</th><th scope="col">{b.name}</th></tr></thead>
        <tbody>{rows.map(([name, f]) => <tr key={name}><th class="l" scope="row">{name}</th><td class="bold">{f(a)}</td><td class="bold">{f(b)}</td></tr>)}</tbody>
      </table>
    </div>
  );
}

export function Nights() {
  const [nights, setNights] = useState<Night[] | null>(null);
  const [open, setOpen] = useState<{ past: Night; runs: Run[] } | null>(null);
  useEffect(() => { void call<Night[]>('nights').then(setNights); }, [nightsChanged.value]);
  if (!nights) return null;
  const here = current();
  // Without a session going on, the night before is what you compare with.
  const other = here ?? (open ? nights.filter((n) => n.start < open.past.start && n.season === open.past.season).map(side)[0] : undefined);
  return (
    <>
      <div class="spread"><h1>Your nights</h1><a href="#/farm">Back to farming</a></div>
      {open && (
        <>
          <h2 style={{ fontSize: '1.5rem' }}>{night(open.past.start)}</h2>
          {other ? <Compare a={side(open.past)} b={other} /> : <p class="dust">{gain(open.past.profit)} FE in {spell(open.past.elapsed_ms)}. There’s no other night to compare with yet.</p>}
          <RunTable runs={open.runs} />
          <div class="row">
            <button type="button" onClick={() => setOpen(null)}>Close this night</button>
            <Sure ask="Delete this night for good?" yes="Delete" go={async () => { await call('night.delete', { id: open.past.id }); setOpen(null); setNights(nights.filter((n) => n.id !== open.past.id)); }}>Delete this night</Sure>
          </div>
        </>
      )}
      {nights.length === 0 ? <p>No finished nights yet. A night lands here when you end the session, or when you’ve been away for three hours.</p> : (
        <div class="wide">
          <table class="roomy">
            <thead><tr><th class="l" scope="col">Night</th><th scope="col">Maps</th><th scope="col">Played</th><th scope="col">FE</th><th scope="col">An hour</th><th><span class="unseen">Open</span></th></tr></thead>
            <tbody>
              {nights.map((n, i) => [n.season && n.season !== nights[i - 1]?.season && <tr key={`s${n.season}`} class="part"><th class="l" colSpan={6} scope="rowgroup">Season {n.season}</th></tr>, (
                <tr key={n.id}>
                  <th class="l" scope="row">{night(n.start)}</th><td>{count(n.maps)}</td><td>{timer(n.elapsed_ms)}</td>
                  <td class={`bold ${tone(n.profit)}`}>{gain(n.profit)}</td><td>{n.per_hour === null ? '' : fe(n.per_hour)}</td>
                  <td><button type="button" class="small" aria-pressed={open?.past.id === n.id} onClick={async () => { setOpen(await call('night', { id: n.id })); scrollTo({ top: 0 }); }}>{here ? 'Compare' : 'Open'}</button></td>
                </tr>
              )])}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}
