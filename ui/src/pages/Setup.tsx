import type { ComponentChildren } from 'preact';
import { useState } from 'preact/hooks';
import { call, inApp, words } from '../bridge';
import { NAME } from '../name';
import { Dialog, Do, Tick } from '../parts';
import { act, change, keyTrouble, lookForUpdate, settings, status, update, updates } from '../store';
import type { Settings } from '../types';
import { Mini } from './Mini';
import { HelperSwitch } from './Minigames';

function Step({ state, title, children }: { state: 'done' | 'now' | 'later'; title: string; children: ComponentChildren }) {
  return <li><Tick state={state} /><div class="text"><h2 class={state === 'now' ? 'look' : ''}>{title}</h2>{children}</div></li>;
}

async function pickFolder(): Promise<string | null> {
  const { open } = await import('@tauri-apps/plugin-dialog');
  return open({ directory: true, title: 'Pick the folder called "Torchlight Infinite"' });
}

function FolderButton() {
  const [typed, setTyped] = useState('');
  const [wrong, setWrong] = useState('');
  const use = async (path: string | null) => {
    setWrong('');
    if (path) try { await act('game.folder', { path }, 'status'); } catch (e) { setWrong(words(e)); }
  };
  return (
    <>
      {inApp ? <Do go={async () => use(await pickFolder())}>Pick the game folder myself</Do> : (
        <form class="row" onSubmit={(e) => { e.preventDefault(); void use(typed); }}>
          <label class="unseen" for="folder">Game folder</label>
          <input id="folder" type="text" placeholder="Game folder" value={typed} onInput={(e) => setTyped(e.currentTarget.value)} /><button>Use this folder</button>
        </form>
      )}
      {wrong && <span role="alert" class="cost bold">{wrong}</span>}
    </>
  );
}

function Stuck({ close }: { close: () => void }) {
  const [copied, setCopied] = useState(false);
  return (
    <Dialog title="If it’s stuck" close={close}>
      <ol class="lines" style={{ fontSize: '1.05rem' }}>
        <li><span><strong>Press Enable Log, not Upload log.</strong> They’re next to each other.</span></li>
        <li><span><strong>Then log in again.</strong> Press Return to login screen, at the bottom of that page. Before that the game leaves most things out.</span></li>
        <li><span><strong>Look again after you restart the game.</strong> Enable Log can be off again.</span></li>
        <li><span><strong>Check the folder.</strong> {status.value?.folder ? `${NAME} is reading ${status.value.folder}` : `${NAME} hasn’t found the game.`}</span></li>
      </ol>
      <p>Still stuck? Copy what {NAME} sees and send it to whoever gave you the app.</p>
      <div class="row"><Do class="main" go={async () => { await navigator.clipboard.writeText(await call<string>('report')); setCopied(true); }}>Copy what {NAME} sees</Do>{copied && <span role="status" class="gain bold">Copied</span>}</div>
    </Dialog>
  );
}

const KEYS: [keyof Settings['keys'], string][] = [
  ['bar', 'Mini window: small, big or off'], ['lock', 'Lock the mini window, so clicks go to the game'], ['craft', 'Crafting window'],
  ['savePiece', 'Save the piece under the mouse'], ['look', 'Minigame helper: look again'],
];

/** "Ctrl+Alt+B" from what was pressed, or null while only Ctrl, Alt or Shift are down. */
function combo(e: KeyboardEvent): string | null {
  const key = /^Key[A-Z]$/.test(e.code) ? e.code.slice(3) : /^Digit\d$/.test(e.code) ? e.code.slice(5) : /^F\d{1,2}$/.test(e.code) ? e.code : null;
  if (!key) return null;
  return [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', key].filter(Boolean).join('+');
}

function Key({ name, label }: { name: keyof Settings['keys']; label: string }) {
  const [asking, setAsking] = useState(false);
  const [wrong, setWrong] = useState('');
  const set = settings.value!;
  const press = async (e: KeyboardEvent) => {
    if (e.key === 'Tab') return;
    e.preventDefault();
    if (e.key === 'Escape') { setAsking(false); setWrong(''); return; }
    const c = combo(e);
    if (!c) return;
    if (!/^F\d/.test(c) && !c.includes('Ctrl') && !c.includes('Alt')) { setWrong('Hold Ctrl or Alt too, so it doesn’t get in the way of typing.'); return; }
    const other = KEYS.find(([k]) => k !== name && set.keys[k] === c);
    if (other) { setWrong(`That one is already used for \u201c${other[1]}\u201d.`); return; }
    await change({ keys: { [name]: c } });
    setAsking(false); setWrong('');
  };
  const taken = keyTrouble.value.includes(name);
  return (
    <div>
      <span>{label}</span>
      <span class="row">
        {asking ? <button type="button" class="main" autofocus ref={(b) => b?.focus()} onKeyDown={(e) => void press(e)} onBlur={() => { setAsking(false); setWrong(''); }}>Press the new keys, or Escape</button>
          : <><kbd>{set.keys[name].replaceAll('+', ' + ')}</kbd><button type="button" class="small" onClick={() => setAsking(true)} aria-label={`Change the keys for: ${label}`}>Change</button></>}
      </span>
      {(wrong || taken) && <span class="why look" role="alert">{wrong || 'Another program uses these keys. Pick others.'}</span>}
    </div>
  );
}

export function Size({ value, set, name, least = 0.7, most = 2 }: { value: number; set: (n: number) => Promise<void>; name: string; least?: number; most?: number }) {
  // From whatever size you pulled it to, the next round one.
  const step = (by: 1 | -1) => { const now = Math.round(value * 100) / 10; return set(Math.min(most, Math.max(least, (by > 0 ? Math.floor(now) + 1 : Math.ceil(now) - 1) / 10))); };
  return <span class="row"><Do go={() => step(-1)} disabled={value <= least} aria-label={`Smaller text ${name}`}>Smaller</Do><span style={{ minWidth: '3.4rem', textAlign: 'center' }}>{Math.round(value * 100)}%</span><Do go={() => step(1)} disabled={value >= most} aria-label={`Bigger text ${name}`}>Bigger</Do></span>;
}

/** Looks for a new version now. It also looks by itself, now and then. */
function Newest() {
  const [none, setNone] = useState(false);
  if (none) return <span role="status">You have the newest one.</span>;
  return <Do class="small" go={async () => { await lookForUpdate(); if (update.value) scrollTo({ top: 0 }); else setNone(true); }}>Look for a new version</Do>;
}

export function Setup() {
  const [stuck, setStuck] = useState(false);
  const s = status.value, set = settings.value;
  if (!s || !set) return null;
  const found = s.state !== 'no-game';
  const on = s.talking === true && s.running, sorted = on && s.sorted;
  const done = found && on && sorted;
  return (
    <>
      <div>
        <h1>{done ? 'You’re set' : 'Three steps and you’re set'}</h1>
        <p class="under-it">{done ? `If Enable Log is off again after a restart, ${NAME} tells you.` : 'Each one ticks itself off when it works.'}</p>
      </div>
      <ol class="steps">
        <Step state={found ? 'done' : 'now'} title="Find the game"><p class="dust">{found ? (s.chosen ? 'Using the folder you picked.' : 'Found it on this PC.') : 'It isn’t in the usual places. Pick its folder below.'}</p></Step>
        <Step state={on ? 'done' : found ? 'now' : 'later'} title="Press Enable Log in the game">
          <p>Press Esc in the game. Enable Log is a button on the page that opens, under Other.</p>
          <div class="path" aria-hidden="true"><span>Esc</span><span>Other</span><span style={{ borderColor: 'var(--look)' }}>Enable Log</span></div>
          <p class="dust">{NAME} tells you when it’s off, so you never lose a night of loot.</p>
        </Step>
        <Step state={sorted ? 'done' : on ? 'now' : 'later'} title="Log in again">
          <p>Press Return to login screen, at the bottom of the same page, and log in.</p>
          <p class="dust">{sorted && !s.whole ? `Your loot counts already. ${NAME} only learns what you wear and the prices you check once you’ve logged in again.` : `That tells ${NAME} what’s in your bag and what you wear.`}</p>
        </Step>
      </ol>
      <div class="row"><button type="button" onClick={() => setStuck(true)}>It’s stuck, help me</button><FolderButton /></div>
      {stuck && <Stuck close={() => setStuck(false)} />}

      <h2 style={{ fontSize: '1.35rem', marginTop: '.6rem' }}>How it looks and works</h2>
      <div class="set">
        <Mini help />
        <div><label class="row" style={{ gap: '.8rem' }}><input type="checkbox" checked={set.bar.locked} onChange={(e) => void change({ bar: { locked: e.currentTarget.checked } })} />Lock the mini window, so your clicks go to the game</label></div>
        <div><span>Size of the mini window</span><Size name="of the mini window" least={0.5} most={3} value={set.bar.text} set={(text) => change({ bar: { text } })} /></div>
        <div><span>Text size in this window</span><Size name="in this window" value={set.text} set={(text) => change({ text })} /></div>
        <div><label class="row" style={{ gap: '.8rem' }}><input type="checkbox" checked={set.craft.auto} onChange={(e) => void change({ craft: { auto: e.currentTarget.checked } })} />Open the crafting window by itself when you open the crafter</label>
          <span class="why">It turns to the piece you put in the crafter, and ticks off what’s on it by now.</span>
          {set.craft.screen && <span class="row why">It also opens with the screen the game calls {set.craft.screen}. Isn’t that the crafter? <Do class="small" go={() => change({ craft: { screen: null } })}>Leave it out</Do></span>}</div>
        <div><label class="row" style={{ gap: '.8rem' }}><input type="checkbox" checked={set.pictures} onChange={(e) => void change({ pictures: e.currentTarget.checked })} />Real pictures, from your own bag</label>
          <span class="why">When you open your bag in the game, {NAME} takes the pictures of your things from the screen. They stay on this PC.</span></div>
        <HelperSwitch />
        {KEYS.map(([k, label]) => <Key key={k} name={k} label={label} />)}
      </div>
      <div class="row dust"><span>Version {s.version}.</span>{updates.value && <Newest />}<a href="#/credits">Who made the parts of this</a></div>
    </>
  );
}
