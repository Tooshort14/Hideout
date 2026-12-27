import type { Advice } from '../types';

/** What to do now, and why. */
export function Say({ a }: { a: Advice }) {
  return (
    <div class="col" aria-live="polite">
      <h1>{a.headline}</h1>
      {a.why && <p class="dust">{a.why}</p>}
      {a.doubt && <p class="note">{a.doubt}</p>}
    </div>
  );
}

const UNIT: Record<string, string> = { score: 'Where it ends', loot: 'Loot to expect, in Chromatics', gain: 'How much better', chance: 'Chance to finish the day' };

/** Every choice with its number, the best one marked. */
export function Choices({ a }: { a: Advice }) {
  if (!a.choices.length) return null;
  return (
    <div>
      {UNIT[a.unit] && a.choices.some((c) => c.value) && <p class="dust" style={{ textAlign: 'right' }}>{UNIT[a.unit]}</p>}
      <div class="lines">{a.choices.map((c, i) => <p key={`${i}${c.label}`} class={c.best ? 'gain bold' : ''}><span>{c.label}{c.best && <span class="unseen">, the best one</span>}</span><span class="n">{c.value}</span></p>)}</div>
    </div>
  );
}
