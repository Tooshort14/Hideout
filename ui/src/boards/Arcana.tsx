import { useState } from 'preact/hooks';
import { Do, Sure } from '../parts';
import { act } from '../store';
import type { Cell, Note, Path, Rarity } from '../types';
import { RARITIES } from '../types';
import { some } from '../words';
import { Say } from './Say';
import { Steps } from './Steps';

const todo = (cmd: string, args: object = {}) => act(cmd, args, 'minigame');
const cap = (s: string) => s[0].toUpperCase() + s.slice(1);

function what(c: Cell | null): string {
  if (!c) return '';
  if (c.kind === 'chest') return `${cap(c.rarity)} chest`;
  if (c.kind === 'notes') return some(c.n, 'note');
  if (c.kind === 'raise') return `Up to ${c.cap}${c.n > 1 ? ` \u00d7${c.n}` : ''}`;
  return { empty: '', trap: 'Trap', heal: 'Life', event: '?' }[c.kind];
}

const same = (a: Cell | null, b: Cell | null) => JSON.stringify(a) === JSON.stringify(b);

/** What the next click puts on the board. */
function Brush({ cell, set }: { cell: Cell | null; set: (c: Cell | null) => void }) {
  const [n, setN] = useState(1);
  const B = ({ c, children, look, says }: { c: Cell | null; children: string; look?: string; says?: string }) => <button type="button" class={look} aria-label={says} aria-pressed={same(cell, c)} onClick={() => set(c)}>{children}</button>;
  return (
    <div class="brush" role="group" aria-label="What to put on the board">
      <div class="row"><B c={{ kind: 'trap' }}>Trap</B><B c={{ kind: 'heal' }}>Life</B><B c={{ kind: 'event' }}>?</B><B c={null}>Empty</B><span>Notes</span>{[1, 2, 3].map((k) => <B key={k} c={{ kind: 'notes', n: k }} says={some(k, 'note')}>{String(k)}</B>)}</div>
      <div class="row"><span>Chest</span>{RARITIES.map((r) => <B key={r} c={{ kind: 'chest', rarity: r }} look={`r-${r}`}>{cap(r)}</B>)}</div>
      <div class="row"><span>Up to</span>{RARITIES.slice(1, 5).map((r) => <B key={r} c={{ kind: 'raise', cap: r, n }} look={`r-${r}`} says={`Raises chests up to ${r}`}>{cap(r)}</B>)}
        {[1, 2, 3].map((k) => <button key={k} type="button" aria-pressed={n === k} aria-label={`Raises ${some(k, 'chest')}`} onClick={() => { setN(k); if (cell?.kind === 'raise') set({ ...cell, n: k }); }}>{'\u00d7'}{k}</button>)}</div>
    </div>
  );
}

const ANY = 0b111111, ODD = 0b010101, EVEN = 0b101010;

function AddNote({ add }: { add: (n: Note) => Promise<unknown> }) {
  const [back, setBack] = useState(false);
  const move = (faces: number) => add({ kind: 'move', back, faces });
  const [n, setN] = useState(1);
  return (
    <div class="brush" role="group" aria-label="Add a note">
      <div class="row"><button type="button" aria-pressed={!back} onClick={() => setBack(false)}>Move</button><button type="button" aria-pressed={back} onClick={() => setBack(true)}>Back</button>
        {[1, 2, 3, 4, 5, 6].map((f) => <Do key={f} aria-label={`${back ? 'Back' : 'Move'} ${f}`} go={() => move(1 << (f - 1))}>{f}</Do>)}</div>
      <div class="row"><span>Pick from</span><Do go={() => move(ANY)}>Any</Do><Do go={() => move(ODD)}>Odd</Do><Do go={() => move(EVEN)}>Even</Do><Do go={() => move(0b111)}>1 to 3</Do><Do go={() => move(0b111000)}>4 to 6</Do></div>
      <div class="row"><span>Up to</span>{RARITIES.slice(1, 5).map((r) => <Do key={r} class={`r-${r}`} aria-label={`Note that raises up to ${r}`} go={() => add({ kind: 'raise', cap: r, n })}>{cap(r)}</Do>)}
        {[1, 2, 3].map((k) => <button key={k} type="button" aria-pressed={n === k} aria-label={`The note raises ${some(k, 'chest')}`} onClick={() => setN(k)}>{'\u00d7'}{k}</button>)}</div>
    </div>
  );
}

export function Arcana({ p }: { p: Path }) {
  const [brush, setBrush] = useState<Cell | null>({ kind: 'trap' });
  const [adding, setAdding] = useState(false);
  const set = (args: object) => todo('arcana.set', args);
  const open = adding || p.owed > 0;
  return (
    <>
      <Say a={p.advice} />
      {p.advice.ask === 'die' && <div class="row faces" role="group" aria-label="What the die shows">{[1, 2, 3, 4, 5, 6].map((d) => <Do key={d} class="main" aria-label={`The die shows ${d}`} go={() => set({ die: d })}>{d}</Do>)}</div>}
      {p.plays.length > 0 && (
        <div class="lines plays">{p.advice.choices.slice(0, 3).map((c, i) => <p key={c.label} class={c.best ? 'gain bold' : ''}><span>{c.label}</span><span class="row" style={{ flexWrap: 'nowrap' }}><span>{c.value}</span><Do class={c.best ? 'main small' : 'small'} aria-label={`I did this: ${c.label}`} go={() => todo('arcana.did', { play: p.plays[i] })}>Did it</Do></span></p>)}</div>
      )}
      <div class="path-board" role="group" aria-label="The board. Click a cell to put on it what you picked below.">
        {p.rows.flat().map((c) => (
          <button key={c.n} type="button" class={`${c.here ? 'here' : ''} ${c.to ? 'to' : ''} ${c.cell && 'rarity' in c.cell ? `r-${c.cell.rarity}` : c.cell?.kind === 'raise' ? `r-${c.cell.cap}` : ''}`}
            aria-label={`Cell ${c.n}${c.here ? ', you are here' : ''}: ${what(c.cell) || 'empty'}`} onClick={() => void todo('arcana.cell', { n: c.n, cell: same(c.cell, brush) ? null : brush })}>
            <small>{c.n}{c.here ? ' you' : ''}</small><span>{what(c.cell)}</span>
          </button>
        ))}
      </div>
      <Brush cell={brush} set={setBrush} />
      <div class="row" style={{ gap: '.4rem 1rem' }}>
        <Steps name="Life" value={p.life} low={0} high={6} set={(life) => set({ life })} />
        <Steps name="Cell" value={p.at} low={1} high={80} set={(at) => set({ at })} />
        {p.die > 0 && <Steps name="Die" value={p.die} low={1} high={6} set={(die) => set({ die })} />}
      </div>
      <div class="col">
        <div class="spread">
          <div class="row"><h2>Chests</h2><span class="dust">{p.chests.length} of 7</span>{p.chests.map((r: Rarity, i: number) => <Do key={i} class={`small r-${r}`} aria-label={`Take the ${r} chest off`} go={() => set({ chests: p.chests.filter((_, k) => k !== i) })}>{cap(r)}</Do>)}</div>
          <Sure small ask="Start over with an empty board?" yes="New board" go={() => todo('arcana.new')}>New board</Sure>
        </div>
        <div class="row"><h2>Notes</h2><span class="dust">{p.hand.length} of 10</span>{p.hand.map((h, i) => <Do key={i} class="small" aria-label={`Take ${h.label} out of the hand`} go={() => set({ hand: p.hand.filter((_, k) => k !== i).map((x) => x.note) })}>{h.label}</Do>)}
          {p.owed === 0 && <button type="button" class="small" aria-expanded={open} onClick={() => setAdding(!adding)}>{adding ? 'Done adding' : 'Add a note'}</button>}
          {p.owed > 0 && <Do class="small" go={() => set({ owed: 0 })}>I got none</Do>}</div>
        {open && <AddNote add={(n) => set({ hand: [...p.hand.map((h) => h.note), n] })} />}
      </div>
    </>
  );
}
