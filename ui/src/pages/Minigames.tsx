import { useState } from 'preact/hooks';
import { Arcana } from '../boards/Arcana';
import { Mistville } from '../boards/Mistville';
import { call, inApp } from '../bridge';
import { NAME } from '../name';
import { Do } from '../parts';
import { act, change, minigame, settings } from '../store';
import type { Game } from '../types';
import { keys, some } from '../words';
import { Size } from './Setup';

/** The switch for the helpers, with what there is to know before turning them on. */
export function HelperSwitch() {
  const set = settings.value!;
  return (
    <div>
      <label class="row" style={{ gap: '.8rem' }}><input type="checkbox" checked={set.helpers.on} onChange={(e) => void change({ helpers: { on: e.currentTarget.checked } })} />Let the minigame helpers read my screen</label>
      <span class="why">The game’s makers say loot calculators are fine, but haven’t said that about reading the screen, so it’s your call. {NAME} only ever looks: every click is yours.</span>
    </div>
  );
}

const READS: [Game, string, string][] = [
  ['vorax', 'Vorax', 'Circles the card and the tanks to pick, and says what score each card leads to.'],
  ['tartarus', 'Tartarus', 'Circles the next move on the prison board.'],
  ['voidSea', 'Void Sea', 'Circles the best Seal Whisper, going by the ones you already have.'],
];
const HAND: [Game, string, string][] = [
  ['arcana', 'Arcana', 'You click in what’s on the board. It plays the rest out and says which move ends best.'],
  ['mistville', 'Mistville', 'You click in what you opened. It says where the Clock Tower can still be and which way finds it.'],
];

function KeepPicture() {
  const [kept, setKept] = useState<{ file: string; many: number } | null>(null);
  return (
    <section class="col" style={{ maxWidth: '48rem' }}>
      <h2>Teach it to read Arcana and Mistville</h2>
      <p class="dust">Those two can’t be read off the screen yet. With pictures of real boards they can learn it. While a board is on your screen, press this. The picture only goes in a folder on your PC, for you to send to whoever gave you the app.</p>
      <div class="row">
        <Do go={async () => setKept(await call('minigame.keep', { game: minigame.value.game ?? 'board' }))}>Save a picture of the board</Do>
        {kept && inApp && <Do go={async () => { const { revealItemInDir } = await import('@tauri-apps/plugin-opener'); await revealItemInDir(kept.file); }}>Show it in its folder</Do>}
        {kept && <span role="status" class="gain bold">Saved. {some(kept.many, 'picture')} so far</span>}
      </div>
    </section>
  );
}

export function Minigames() {
  const set = settings.value, m = minigame.value;
  if (!set) return null;
  const h = set.helpers;
  const skip = (g: Game, on: boolean) => change({ helpers: { skip: on ? h.skip.filter((x) => x !== g) : [...h.skip, g] } });
  const Check = ({ g, title, says }: { g: Game; title: string; says: string }) => (
    <label class="row" style={{ gap: '.8rem', flexWrap: 'nowrap' }}><input type="checkbox" checked={!h.skip.includes(g)} disabled={!h.on} onChange={(e) => void skip(g, e.currentTarget.checked)} /><span><strong>{title}</strong><span class="dust" style={{ display: 'block' }}>{says}</span></span></label>
  );
  return (
    <>
      <div><h1>Minigames</h1><p class="under-it">Advice while you play. It opens by itself when a minigame does, or press {keys(set.keys.look)}.</p></div>
      <div class="set"><HelperSwitch /></div>
      <section class="headed">
        <h2>These read the board by themselves</h2>
        <div class={`set ${h.on ? '' : 'faded'}`}>
          {READS.map(([g, title, says]) => (
            <div key={g}>
              <Check g={g} title={title} says={says} />
              {g === 'vorax' && <label class="row"><span class="dust">Intern Shelley level</span><select disabled={!h.on} value={h.shelley} onChange={(e) => void change({ helpers: { shelley: Number(e.currentTarget.value) } })}>{[1, 2, 3, 4, 5, 6].map((n) => <option key={n} value={n}>{n}</option>)}</select></label>}
              {g === 'voidSea' && <span class="row" role="group" aria-label="What you want from the Void Sea">{([['memories', 'Red Hero Memories'], ['sell', 'Things to sell']] as const).map(([k, t]) => <button key={k} type="button" class="small" disabled={!h.on} aria-pressed={h.sea === k} onClick={() => void change({ helpers: { sea: k } })}>{t}</button>)}</span>}
            </div>
          ))}
          <div><label class="row" style={{ gap: '.8rem' }}><input type="checkbox" checked={h.rings} disabled={!h.on} onChange={(e) => void change({ helpers: { rings: e.currentTarget.checked } })} />Circle the best pick on your game screen</label>
            <span class="why">A light blue circle goes around it, right on top of the game. Without this, only the small window tells you.</span></div>
          <div><span>Text size of the advice</span><Size name="of the advice" value={h.text} set={(text) => change({ helpers: { text } })} /></div>
        </div>
      </section>
      <section class="headed">
        <h2>These you fill in</h2>
        <div class="set">
          {HAND.map(([g, title, says]) => (
            <div key={g}><span style={{ flex: '1 1 20rem' }}><strong>{title}</strong><span class="dust" style={{ display: 'block' }}>{says}</span></span>
              {m.shown && m.game === g ? <Do go={() => act('minigame.close', {}, 'minigame')}>Close the board</Do> : <Do class="main" go={() => act('minigame.open', { game: g }, 'minigame')}>Open the board</Do>}</div>
          ))}
        </div>
      </section>
      {m.shown && m.path && <section class="board" aria-label="Arcana board"><Arcana p={m.path} /></section>}
      {m.shown && m.day && <section class="board" aria-label="Mistville board"><Mistville d={m.day} /></section>}
      <KeepPicture />
    </>
  );
}
