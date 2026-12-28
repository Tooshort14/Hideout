import { useEffect, useState } from 'preact/hooks';
import { call } from '../bridge';
import { Trend } from '../parts';
import { bag } from '../store';
import { Picture } from '../things';
import type { Listed, Prices as All } from '../types';
import { count, each, some } from '../words';
import { Advice, Name, PriceCredit, seenBy, type Thing } from './Bag';
import { NewSeason, seasonIsNew } from './Farm';
import { PriceHistory } from './History';
import { OwnPrices } from './OwnPrices';

const KINDS: [string, string[]][] = [
  ['Compasses', ['compass']], ['Beacons', ['beacon']], ['Probes', ['probe']], ['Memories', ['memory']], ['Divinity', ['divinity']], ['Everything else', []],
];
const named = KINDS.flatMap(([, k]) => k);
const isOf = (i: Listed, kinds: string[]) => (kinds.length ? kinds.includes(i.kind) : !named.includes(i.kind));

type Order = 'worth' | 'up' | 'down';
const ORDERS: [Order, string][] = [['worth', 'Worth the most'], ['up', 'Going up'], ['down', 'Going down']];
/** So little is nothing: the page says neither up nor down of it. */
const moved = (i: Listed) => Math.abs(i.week ?? 0) >= 0.02;
function sorted(items: Listed[], by: Order): Listed[] {
  if (by === 'worth') return [...items].sort((a, b) => b.each - a.each);
  const way = by === 'up' ? 1 : -1;
  return items.filter((i) => moved(i) && i.week! * way > 0).sort((a, b) => (b.week! - a.week!) * way);
}

/** How many rows before the rest waits for a click. */
const FIRST = 40;

export function Prices() {
  const [p, setP] = useState<All | null>(null);
  const [text, setText] = useState('');
  const [kind, setKind] = useState<string | null>(null);
  const [by, setBy] = useState<Order>('worth');
  const [more, setMore] = useState(false);
  const [looking, look] = useState<Thing | null>(null);
  const [typing, setTyping] = useState(false);
  // The bag is told about every new price, so this looks again when that is.
  useEffect(() => { void call<All>('prices').then(setP); }, [bag.value]);
  if (!p) return null;
  const words = text.trim().toLowerCase().split(/\s+/).filter(Boolean);
  // What you search for is searched everywhere, whatever kind you were looking at.
  const found = words.length ? p.items.filter((i) => words.every((w) => i.name.toLowerCase().includes(w))) : kind ? p.items.filter((i) => isOf(i, KINDS.find(([k]) => k === kind)![1])) : p.items;
  const all = sorted(found, by), shown = more ? all : all.slice(0, FIRST), tips = shown.some((i) => i.tip);
  const pick = (f: () => void) => () => { f(); setMore(false); };
  return (
    <>
      <div class="spread">
        <h1>Prices</h1>
        <input type="search" aria-label="Look for an item" placeholder="Any item name" value={text} onInput={(e) => { setText(e.currentTarget.value); setMore(false); }} style={{ flex: '0 1 20rem' }} />
      </div>
      {p.items.length > 0 && (
        <div class="col">
          <div class="row" role="group" aria-label="What to show">
            <button type="button" class="small" aria-pressed={!words.length && !kind} onClick={pick(() => { setKind(null); setText(''); })}>Everything</button>
            {KINDS.map(([k]) => <button key={k} type="button" class="small" aria-pressed={!words.length && kind === k} onClick={pick(() => { setKind(k); setText(''); })}>{k}</button>)}
          </div>
          <div class="row" role="group" aria-label="What comes first">
            {ORDERS.map(([k, t]) => <button key={k} type="button" class="small" aria-pressed={by === k} onClick={pick(() => setBy(k))}>{t}</button>)}
          </div>
        </div>
      )}
      {seasonIsNew() ? <NewSeason /> : p.items.length === 0 && <p>No prices yet. They’re on their way.</p>}
      {p.items.length > 0 && !all.length && <p role="status">{words.length && !found.length ? `No price for \u201C${text.trim()}\u201D.` : by === 'worth' ? 'Nobody has a price for any of these yet.' : `None of these went ${by} this week.`}</p>}
      {shown.length > 0 && (
        <div class="wide">
          <table class="roomy">
            <thead><tr><th class="l" scope="col">Item</th><th scope="col">Price each</th><th scope="col">You get</th><th scope="col">This week</th>{tips && <th scope="col">Sell or keep</th>}<th scope="col">You have</th><th scope="col">Seen by</th></tr></thead>
            <tbody>{shown.map((i) => (
              <tr key={i.id}>
                <th class="l" scope="row"><span class="with-pic"><Picture kind={i.kind} name={i.name} /><Name of={i} look={look} /></span></th>
                <td class="bold">{each(i.each)}</td><td>{each(i.sell)}</td><td><Trend change={i.week} /></td>{tips && <td><Advice tip={i.tip} /></td>}<td>{i.have ? count(i.have) : ''}</td><td class="dust">{seenBy(i)}</td>
              </tr>
            ))}</tbody>
          </table>
        </div>
      )}
      {all.length > FIRST && <div class="row"><button type="button" onClick={() => setMore(!more)}>{more ? `Show the first ${FIRST}` : `Show all ${count(all.length)}`}</button></div>}
      <div class="row" style={{ gap: '.5rem 1rem' }}>
        <button type="button" onClick={() => setTyping(true)}>Your own prices</button>
        <span class="dust">{p.missing.length ? `${some(p.missing.length, 'thing')} of yours ${p.missing.length === 1 ? 'has' : 'have'} no price.` : p.yours.length ? `You typed in ${count(p.yours.length)}.` : 'For things nobody has a price for.'}</span>
      </div>
      <PriceCredit />
      {looking && <PriceHistory key={looking.id} {...looking} close={() => look(null)} />}
      {typing && <OwnPrices close={() => setTyping(false)} />}
    </>
  );
}
