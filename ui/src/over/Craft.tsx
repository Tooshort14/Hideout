import { useState } from 'preact/hooks';
import { Picture } from '../pages/Builds';
import { Do, Tally } from '../parts';
import { act, change, craft, settings } from '../store';
import type { GearLine, Slot } from '../types';
import { count, whose } from '../words';
import { drag, fits, useFit } from './fit';

function Line({ l, slot }: { l: GearLine; slot: Slot }) {
  return (
    <label class="check">
      <input type="checkbox" checked={l.done} onChange={(e) => void act('line.tick', { slot, text: l.text, on: e.currentTarget.checked })} />
      <span class={l.done ? 'dust' : 'need'}>{l.text}{l.yours && <span class="look" style={{ display: 'block', fontSize: '.95rem', fontWeight: 400 }}>Yours: {l.yours}</span>}</span>
    </label>
  );
}

export function Craft() {
  const ref = useFit<HTMLDivElement>();
  const [picture, setPicture] = useState(false);
  const c = craft.value, set = settings.value;
  if (!c || !set) return <div ref={ref} />;
  if (!c.build || !c.piece || !c.slots) return <div ref={ref} class="panel craft"><p>Pick a build to copy first, on the Builds page.</p></div>;
  const p = c.piece, need = p.lines.filter((l) => !l.done), got = p.lines.filter((l) => l.done);
  const size = (by: number) => change({ craft: { text: Math.round((set.craft.text + by) * 100) / 100 } });
  const see = picture || (p.all === 0 && !!p.picture);
  return (
    <div ref={ref} class="panel craft" style={fits}>
      <div class="spread grab" style={{ flexWrap: 'nowrap', alignItems: 'flex-start' }} onMouseDown={(e) => void drag(e)}>
        <div><h1>{p.name ?? p.slot}</h1><p class="dust">From {whose(c.build.author, c.build.name)}</p></div>
        <Do go={() => act('craft.show', { on: false })}>Hide</Do>
      </div>
      <div class="slots" role="group" aria-label="Piece">
        {c.slots.map((s) => <button key={s.slot} type="button" aria-pressed={s.slot === c.slot} disabled={!s.there} onClick={() => { setPicture(false); void act('craft.slot', { slot: s.slot }); }}>{s.slot}</button>)}
      </div>
      {p.all > 0 && <div class="row" style={{ gap: '1rem', borderTop: '2px solid var(--dust)', paddingTop: '.8rem' }}><Tally done={p.done} all={p.all} tall={44} /><p style={{ fontSize: '1.33rem', fontWeight: 700 }}>{p.done === p.all ? `All ${count(p.all)} done` : `${count(p.done)} of ${count(p.all)} done`}</p></div>}
      {see && p.picture ? <Picture id={p.picture} name={p.slot.toLowerCase()} /> : (
        <>
          {need.length > 0 && <div><h2 class="look">Still need</h2>{need.map((l) => <Line key={l.text} l={l} slot={p.slot} />)}</div>}
          {got.length > 0 && <div><h2 class="gain">Already on yours</h2>{got.map((l) => <Line key={l.text} l={l} slot={p.slot} />)}</div>}
        </>
      )}
      {p.part && <p class="look">There’s more on this one. Open it in the game, click it and scroll down.</p>}
      {p.all === 0 && !p.picture && <p>This piece isn’t in the build yet.</p>}
      <div class="row">
        <Do go={() => size(0.1)} disabled={set.craft.text >= 1.95}>Bigger text</Do>
        <Do go={() => size(-0.1)} disabled={set.craft.text <= 0.75}>Smaller text</Do>
        {p.picture && p.all > 0 && <button type="button" onClick={() => setPicture(!picture)}>{picture ? 'Lines' : 'Picture'}</button>}
      </div>
    </div>
  );
}
