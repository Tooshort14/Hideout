import { useEffect, useState } from 'preact/hooks';
import { call, words } from '../bridge';
import { Dialog, Do } from '../parts';
import { bag } from '../store';
import { Picture } from '../things';
import type { Prices } from '../types';
import { count, each } from '../words';

type Of = { id: number; name: string; kind: string; n?: number; each?: number };

function Row({ of, took }: { of: Of; took: (p: Prices) => void }) {
  const [text, setText] = useState(of.each === undefined ? '' : String(of.each));
  const [wrong, setWrong] = useState('');
  const send = async (price: number | null) => {
    setWrong('');
    try { took(await call<Prices>('price.set', { id: of.id, each: price })); } catch (e) { setWrong(words(e)); }
  };
  // 1,5 is how half the world writes 1.5. 1,500 isn't.
  const typed = Number(text.trim().replace(/^(\d+),(\d{1,2})$/, '$1.$2').replaceAll(',', ''));
  const good = text.trim() !== '' && Number.isFinite(typed) && typed > 0;
  return (
    <form class="typed" onSubmit={(e) => { e.preventDefault(); if (good) void send(typed); }}>
      <span class="with-pic"><Picture id={of.id} kind={of.kind} name={of.name} /><span>{of.name}{of.n !== undefined && of.n > 1 && <span class="dust">, {count(of.n)}</span>}</span></span>
      <span class="row">
        <input type="text" inputMode="decimal" aria-label={`What one ${of.name} is worth, in FE`} placeholder="FE for one" value={text} onInput={(e) => setText(e.currentTarget.value)} />
        <button type="submit" class="small" disabled={!good || typed === of.each}>Save</button>
        {of.each !== undefined && <Do class="small" go={() => send(null)} aria-label={`Take back the price of ${of.name}`}>Take back</Do>}
      </span>
      {wrong && <span role="alert" class="cost bold">{wrong}</span>}
    </form>
  );
}

/** Your own prices, for what nobody has one of. */
export function OwnPrices({ close }: { close: () => void }) {
  const [p, setP] = useState<Prices | null>(null);
  const [said, setSaid] = useState('');
  useEffect(() => { void call<Prices>('prices').then(setP); }, [bag.value?.unpriced.length]);
  const took = (next: Prices) => {
    const added = next.yours.find((y) => p?.yours.find((o) => o.id === y.id)?.each !== y.each);
    setSaid(added ? `${added.name} counts for ${each(added.each)} FE now, less the 12.5% tax.` : 'Taken back.');
    setP(next);
  };
  return (
    <Dialog title="Your own prices" close={close}>
      <p>For things nobody has a price for. Type in what one sells for. It counts until somebody checks the real price in the game, and only you see it.</p>
      <p role="status" class={said ? 'gain bold' : 'unseen'}>{said}</p>
      {p && (
        <>
          {p.yours.length > 0 && <section><h3>What you typed in</h3>{p.yours.map((y) => <Row key={`${y.id} ${y.each}`} of={y} took={took} />)}</section>}
          <section><h3>Without a price</h3>{p.missing.length ? p.missing.map((m) => <Row key={m.id} of={m} took={took} />) : <p class="dust">Nothing right now. What you pick up without a price shows up here.</p>}</section>
        </>
      )}
    </Dialog>
  );
}
