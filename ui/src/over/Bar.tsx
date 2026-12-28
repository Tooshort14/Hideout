import type { ComponentChildren } from 'preact';
import { useEffect } from 'preact/hooks';
import { Do } from '../parts';
import { lowText, since } from '../pages/Farm';
import { Big as Total, Flame } from '../things';
import { act, change, farm, settings, status } from '../store';
import type { Farm, Session } from '../types';
import { about, count, fe, gain, timer, tone, tonight } from '../words';
import { drag, fit, useFit } from './fit';
import { Grip } from './Grip';

/** One short line when nothing is being counted. */
function short(): string | null {
  const s = status.value?.state;
  if (s === 'log-off') return 'Enable Log is off';
  if (s === 'no-game') return 'Can\u2019t find the game';
  return null;
}

/** The small one: a thin line with only the numbers you picked. One that has no value yet isn't there yet. */
function Small({ f, s, show }: { f: Farm; s: Session | null; show: string[] }) {
  const bad = short(), run = s?.runs[0]?.now ? s.runs[0] : undefined, last = f.last?.[0];
  if (bad) return <p><b class="look">{bad}</b></p>;
  const part = (k: string, name: string, value: ComponentChildren, look = '') => <p key={k}>{name && <span>{name}</span>}<b class={look}>{value}</b></p>;
  const total = part('tonight', tonight(s ? s.start : f.at).toLowerCase(), s ? gain(s.profit) : '0', s ? tone(s.profit) : '');
  const all = [
    show.includes('tonight') && total,
    show.includes('hour') && s?.perHour != null && part('hour', 'an hour', fe(s.perHour)),
    show.includes('minute') && s?.perMinute != null && part('minute', 'a minute', fe(s.perMinute)),
    show.includes('map') && run && part('map', run.story ? 'story' : 'map', gain(run.profit), tone(run.profit)),
    show.includes('time') && run && !s?.paused && part('time', '', timer(run.time + (run.inside ? since(f) : 0))),
    show.includes('maps') && !!s?.maps && part('maps', 'maps', count(s.maps)),
    show.includes('drop') && last && part('drop', last.name, fe(last.worth), last.lucky ? 'look' : ''),
  ].filter(Boolean);
  return (
    <>
      <Flame />
      {status.value?.state === 'sort-bag' && <p><b class="look">Log in again, or sort your bag</b></p>}
      {all.length ? all : total}
      {s?.paused && <p><b class="look">paused</b></p>}
    </>
  );
}

function Big({ f, s }: { f: Farm; s: Session | null }) {
  const tick = since(f), bad = short(), run = s?.runs[0], set = settings.value!;
  return (
    <>
      <div class="cap"><h1>{tonight(s ? s.start : f.at)}{s?.paused ? ', paused' : ''}</h1><Total>{s ? gain(s.profit) : '0'}</Total></div>
      {bad && <p class="note">{bad}, so nothing is counted.</p>}
      {!bad && status.value?.state === 'sort-bag' && <p class="note">Log in again in the game, or sort your bag once.</p>}
      <div class="lines">
        <p><span>An hour</span><span class="n">{s?.perHour != null ? fe(s.perHour) : 'Not yet'}</span></p>
        {s?.perMinute != null && <p><span>A minute in maps</span><span class="n">{fe(s.perMinute)}</span></p>}
        {s?.perHourPlain != null && <p><span>Without your {s.lucky.length === 1 ? 'lucky drop' : `${s.lucky.length} lucky drops`}</span><span class="n">{fe(s.perHourPlain)}</span></p>}
        {!!s?.maps && <p><span>Maps{s.avgMap ? `, ${about(s.avgMap)} each` : ''}</span><span class="n">{count(s.maps)}</span></p>}
        {run?.now && <p><span>{run.story ? 'The story' : 'This map'}, {timer(run.time + (run.inside ? tick : 0))} in</span><span class={`n ${tone(run.profit)}`}>{gain(run.profit)}</span></p>}
        {f.last?.slice(0, s?.perHourPlain != null ? 2 : 3).map((d) => <p key={`${d.at}${d.name}`} class={`drop ${d.lucky ? 'look bold' : ''}`}><span>{d.name}{d.lucky ? ', lucky' : d.n > 1 ? `, ${count(d.n)}` : ''}</span><span class="bold">{fe(d.worth)}</span></p>)}
      </div>
      {f.low?.slice(0, 2).map((l) => <p key={l.name} class="note">{lowText(l)}</p>)}
      {set.bar.locked ? <p class="dust">Locked. {set.keys.lock.replaceAll('+', ' + ')} unlocks it.</p> : (
        <div class="row">
          {s && <Do class="small" go={() => act(s.paused ? 'farm.resume' : 'farm.pause', {}, 'farm')}>{s.paused ? 'Carry on' : 'Pause'}</Do>}
          <button type="button" class="small" onClick={() => void change({ bar: { big: false } })}>Small</button>
          <button type="button" class="small" onClick={() => void change({ bar: { locked: true } })}>Lock</button>
        </div>
      )}
    </>
  );
}

/** The mini window. */
export function Bar() {
  const ref = useFit<HTMLDivElement>();
  const f = farm.value, set = settings.value;
  // In another corner, another one of its own corners stays put.
  useEffect(() => void fit(true), [String(set?.bar.at)]);
  if (!f || !set) return <div ref={ref} />;
  const { big, locked, show, text } = set.bar;
  const hold = (e: MouseEvent) => {
    // Once you hold it, the mouse is Windows' until you let go. All that's left of a double click is its second press.
    if (e.button === 0 && e.detail === 2 && !big && !(e.target as HTMLElement).closest('button')) void change({ bar: { big: true } });
    else void drag(e);
  };
  return (
    <div ref={ref} class={`${big ? 'panel mini' : 'strip'} ${locked ? '' : 'grab'}`} onMouseDown={hold}>
      {big ? <Big f={f} s={f.session} /> : <Small f={f} s={f.session} show={show} />}
      {!locked && <Grip box={ref} text={text} keep={(text) => void change({ bar: { text } })} />}
    </div>
  );
}
