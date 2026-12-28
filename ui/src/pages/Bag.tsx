import { useEffect, useState } from 'preact/hooks';
import { call } from '../bridge';
import { Do, Trend } from '../parts';
import { act, bag, now, real, settings, status } from '../store';
import { Big, Card, Picture } from '../things';
import type { Bag as BagView, Found, Priced, Tip } from '../types';
import { ago, because, count, date, each, fe, loses, sell, some } from '../words';
import { NewSeason, seasonIsNew, together, unheard } from './Farm';
import { PriceBox, PriceHistory } from './History';
import { OwnPrices } from './OwnPrices';

export interface Thing { id: number; name: string }

/** An item's name. Clicking it shows how its price went. */
export function Name({ of, look }: { of: Thing; look: (t: Thing) => void }) {
  return <button type="button" class="name" onClick={() => look({ id: of.id, name: of.name })}>{of.name}</button>;
}

export function Advice({ tip }: { tip: Tip | null }) {
  const day = bag.value?.season.day ?? null;
  return tip && <span class={`bold ${tip.sell ? 'look' : 'gain'}`} title={because(tip, day)}>{tip.sell ? sell(tip, day) : <>Keep<span class="more"> until day {tip.day}</span></>}</span>;
}

/** What's under a card: what to do with it, or else how its price is doing. */
function Under({ i }: { i: Priced }) {
  const day = bag.value?.season.day ?? null;
  if (!i.tip) return i.week === null ? null : <Trend change={i.week} />;
  return <span class={i.tip.sell ? 'sell' : 'keep'} title={because(i.tip, day)}>{i.tip.sell ? sell(i.tip, day) : 'Keep'}</span>;
}

/** Whether you want the bag as a list. Only this window's business, so it isn't one of the settings. */
const LIST = 'bag-as-list';
function kept(): boolean { try { return localStorage.getItem(LIST) === '1'; } catch { return false; } }
function keep(list: boolean) { try { localStorage.setItem(LIST, list ? '1' : '0'); } catch { /* Then it's cards again next time. */ } }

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

/** Who saw it go for that. */
export const seenBy = (f: Found): string => (f.from === 'typed' ? 'your own price' : f.from === 'own' ? 'you' : f.who ?? (f.players ? some(f.players, 'player') : ''));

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
            <td class="dust">{seenBy(f)}</td></tr>
        ))}</tbody>
      </table>
    </div>
  );
}

export function Bag() {
  const [text, setText] = useState('');
  const [looking, look] = useState<Thing | null>(null);
  const [list, setList] = useState(kept);
  const [typing, setTyping] = useState(false);
  const b = bag.value;
  if (!b) return null;
  const tips = b.items.some((i) => i.tip), first = b.sell[0] ?? b.up[0], full = b.items.length > 0 || b.unpriced.length > 0;
  return (
    <>
      <div class="spread" style={{ alignItems: 'flex-end' }}>
        <div style={{ flex: '1 1 14rem' }}><h1 class="title">Your bag</h1>{full && !text.trim() && <><Big>{fe(b.total)}</Big><p class="under-it">if you sold it all, after the 12.5% tax</p></>}</div>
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
          <div class="spread">
            <div style={{ flex: '1 1 20rem' }}>{seasonIsNew() ? <NewSeason /> : <Season b={b} />}</div>
            <div class="row" role="group" aria-label="How to show it">{([[false, 'Cards'], [true, 'List']] as const).map(([l, t]) => <button key={t} type="button" class="small" aria-pressed={list === l} onClick={() => { setList(l); keep(l); }}>{t}</button>)}</div>
          </div>
          {settings.value?.pictures && b.items.length > 0 && !b.items.some((i) => real(i.id)) && <p class="dust">Open your bag in the game once, and the real pictures come here.</p>}
          {!list ? <ul class="things" aria-label="In your bag">{b.items.map((i) => <Card key={i.id} of={i} open={i.from === 'fe' ? undefined : () => look({ id: i.id, name: i.name })}><Under i={i} /></Card>)}</ul> : <div class="wide">
            <table class="roomy">
              <thead><tr><th class="l" scope="col">Item</th><th scope="col">You have</th><th scope="col">Price each</th><th scope="col">Worth</th><th scope="col">This week</th>{tips && <th scope="col">Sell or keep</th>}</tr></thead>
              <tbody>{b.items.map((i) => (
                <tr key={i.id}><th class="l" scope="row"><span class="with-pic"><Picture id={i.id} kind={i.kind} name={i.name} />{i.from === 'fe' ? <span>{i.name}</span> : <Name of={i} look={look} />}</span></th><td>{count(i.n)}</td><td>{each(i.each)}</td><td class="bold">{fe(i.worth)}</td><td><Trend change={i.week} /></td>{tips && <td><Advice tip={i.tip} /></td>}</tr>
              ))}</tbody>
            </table>
          </div>}
          {first && (
            <div class="pair">
              <section class="box gold headed">
                <div class="cap"><h2>{b.sell.length ? 'Sell these first' : 'Prices are up on these'}</h2></div>
                <div class="in"><div class="lines">
                  {b.sell.length ? b.sell.map((s) => <p key={s.id} class="stacked"><Name of={s} look={look} /><span class="look">{s.tip && loses(s.tip, s.worth)}</span></p>)
                    : b.up.map((u) => <p key={u.id}><Name of={u} look={look} /><span class="bold"><Trend change={u.week} tail=" this week" /></span></p>)}
                </div></div>
              </section>
              <PriceBox key={first.id} id={first.id} name={first.name} />
            </div>
          )}
          {b.unpriced.length > 0 && (
            <details><summary>{some(b.unpriced.length, 'more thing')} without a price</summary>
              <p class="dust" style={{ marginTop: '.5rem' }}>{b.unpriced.map((u) => `${u.name}${u.n > 1 ? `, ${count(u.n)}` : ''}`).join('; ')}</p>
              <div class="row" style={{ marginTop: '.6rem' }}><button type="button" onClick={() => setTyping(true)}>Type in what they’re worth</button></div></details>
          )}
          {typing && <OwnPrices close={() => setTyping(false)} />}
        </>
      )}
      <PriceCredit />
      {looking && <PriceHistory key={looking.id} {...looking} close={() => look(null)} />}
    </>
  );
}
