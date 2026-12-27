import { useEffect, useState } from 'preact/hooks';
import { call } from '../bridge';
import { Do, Trend } from '../parts';
import { act, bag, now, status } from '../store';
import type { Bag as BagView, Found, Tip } from '../types';
import { ago, because, count, date, each, fe, loses, sell, some } from '../words';
import { NewSeason, seasonIsNew, together, unheard } from './Farm';
import { PriceHistory } from './History';

interface Thing { id: number; name: string }

/** An item's name. Clicking it shows how its price went. */
function Name({ of, look }: { of: Thing; look: (t: Thing) => void }) {
  return <button type="button" class="name" onClick={() => look({ id: of.id, name: of.name })}>{of.name}</button>;
}

function Advice({ tip }: { tip: Tip | null }) {
  const day = bag.value?.season.day ?? null;
  return tip && <span class={`bold ${tip.sell ? 'look' : 'gain'}`} title={because(tip, day)}>{tip.sell ? sell(tip, day) : <>Keep<span class="more"> until day {tip.day}</span></>}</span>;
}

/** What the tips go by, or why there are none yet. */
function Season({ b }: { b: BagView }) {
  if (!b.season.day) return null;
  if (b.season.earlier) return <p><b>Day {b.season.day} of the season.</b> <span class="dust">Sell or keep goes by how prices went last season. Click an item to see it.</span></p>;
  return b.items.some((i) => i.tip) ? null : <p class="dust">Tips to sell or keep start with the {b.season.next ? `new season on ${date(b.season.next)}` : 'next season'}. They’ll go by how prices went in this one: click an item to see that.</p>;
}

export function PriceCredit() {
  const p = status.value?.prices;
  if (!p) return null;
  return (
    <p class="dust">
      Prices from <a href="https://tlicompanion.com" target="_blank" rel="noreferrer">tlicompanion.com</a>
      {p.at && p.count ? `, ${ago(now.value - p.at)}` : ''}.{!seasonIsNew() && ` A price you${together() ? ' or a friend' : ''} check${together() ? 's' : ''} in the game counts first: click an item in your bag and press Price Check.${unheard()}`}
      {p.error && <span class="look"> Couldn’t get new prices: {p.error}</span>}{' '}
      {p.error && <Do class="small" go={() => act('prices.refresh', {}, 'bag')}>Try again</Do>}
    </p>
  );
}

function Check({ text, look }: { text: string; look: (t: Thing) => void }) {
  const [found, setFound] = useState<Found[] | null>(null);
  useEffect(() => {
    let on = true;
    const t = setTimeout(() => void call<Found[]>('price.find', { text }).then((f) => { if (on) setFound(f); }), 120);
    return () => { on = false; clearTimeout(t); };
  }, [text]);
  if (!found) return null;
  if (!found.length) return <p role="status">No price for “{text}”.</p>;
  const tips = found.some((f) => f.tip);
  return (
    <div class="wide" role="status">
      <table>
        <thead><tr><th class="l" scope="col">Item</th><th scope="col">Price each</th><th scope="col">You get</th><th scope="col">This week</th>{tips && <th scope="col">Sell or keep</th>}<th scope="col">Seen by</th></tr></thead>
        <tbody>{found.map((f) => (
          <tr key={f.id}><th class="l" scope="row"><Name of={f} look={look} /></th><td class="bold">{each(f.each)}</td><td>{each(f.sell)}</td><td><Trend change={f.week} /></td>{tips && <td><Advice tip={f.tip} /></td>}
            <td class="dust">{f.from === 'own' ? 'you' : f.who ?? (f.players ? `${count(f.players)} players` : '')}</td></tr>
        ))}</tbody>
      </table>
    </div>
  );
}

export function Bag() {
  const [text, setText] = useState('');
  const [looking, look] = useState<Thing | null>(null);
  const b = bag.value;
  if (!b) return null;
  const tips = b.items.some((i) => i.tip);
  return (
    <>
      <div class="spread">
        <h1>Your bag</h1>
        <label class="row" style={{ gap: '.7rem', flex: '0 1 23rem', flexWrap: 'nowrap' }}><span style={{ whiteSpace: 'nowrap' }}>Price check</span>
          <input type="search" placeholder="Any item name" value={text} onInput={(e) => setText(e.currentTarget.value)} style={{ flex: '1 1 auto' }} /></label>
      </div>
      {text.trim() ? <Check text={text.trim()} look={look} /> : !b.known ? (
        <p style={{ fontSize: '1.15rem', maxWidth: '38rem' }}>Hideout hasn’t seen your bag yet. Log in again in the game with Enable Log on, or press the sort button in your bag once.</p>
      ) : !b.items.length && !b.unpriced.length ? (
        <p style={{ fontSize: '1.15rem', maxWidth: '38rem' }}>Your bag is empty. What you pick up shows up here by itself.</p>
      ) : (
        <>
          {!b.sorted && <p class="note">Log in again in the game, or sort your bag once. Until then some things may be missing here.</p>}
          <div class="pair">
            <div><p class="big fits">{fe(b.total)} FE</p><p class="under">if you sold it all, after the 12.5% tax</p></div>
            {b.sell.length > 0 ? (
              <div class="headed"><h2>Sell these first</h2>
                <div class="lines">{b.sell.map((s) => <p key={s.id}><Name of={s} look={look} /><span class="look">{s.tip && loses(s.tip, s.worth)}</span></p>)}</div>
              </div>
            ) : b.up.length > 0 && (
              <div class="headed"><h2>Prices are up on these</h2>
                <div class="lines">{b.up.map((u) => <p key={u.id}><span>{u.name}</span><span class="bold"><Trend change={u.week} tail=" this week" /></span></p>)}</div>
              </div>
            )}
          </div>
          {seasonIsNew() ? <NewSeason /> : <Season b={b} />}
          <div class="wide">
            <table class="roomy">
              <thead><tr><th class="l" scope="col">Item</th><th scope="col">You have</th><th scope="col">Price each</th><th scope="col">Worth</th><th scope="col">This week</th>{tips && <th scope="col">Sell or keep</th>}</tr></thead>
              <tbody>{b.items.map((i) => (
                <tr key={i.id}><th class="l" scope="row">{i.from === 'fe' ? i.name : <Name of={i} look={look} />}</th><td>{count(i.n)}</td><td>{each(i.each)}</td><td class="bold">{fe(i.worth)}</td><td><Trend change={i.week} /></td>{tips && <td><Advice tip={i.tip} /></td>}</tr>
              ))}</tbody>
            </table>
          </div>
          {b.unpriced.length > 0 && (
            <details><summary>{some(b.unpriced.length, 'more thing')} without a price</summary>
              <p class="dust" style={{ marginTop: '.5rem' }}>{b.unpriced.map((u) => `${u.name}${u.n > 1 ? `, ${count(u.n)}` : ''}`).join('; ')}</p></details>
          )}
        </>
      )}
      <PriceCredit />
      {looking && <PriceHistory key={looking.id} {...looking} close={() => look(null)} />}
    </>
  );
}
