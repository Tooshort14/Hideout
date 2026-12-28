import './style.css';
import type { ComponentType } from 'preact';
import { render } from 'preact';
import { useEffect, useState } from 'preact/hooks';
import { call, inApp, words } from './bridge';
import { NAME } from './name';
import { Bar } from './over/Bar';
import { Craft } from './over/Craft';
import { Helper } from './over/Helper';
import { Marks } from './over/Marks';
import { Say } from './over/Say';
import { Bag } from './pages/Bag';
import { Builds } from './pages/Builds';
import { Credits } from './pages/Credits';
import { Farm } from './pages/Farm';
import { Friends } from './pages/Friends';
import { Maps } from './pages/Maps';
import { Minigames } from './pages/Minigames';
import { Nights } from './pages/Nights';
import { Prices } from './pages/Prices';
import { Setup } from './pages/Setup';
import { Do } from './parts';
import { Flame } from './things';
import { later, settings, start, status, update } from './store';

const PAGES: Record<string, { title: string; page: ComponentType; under?: string }> = {
  farm: { title: 'Farming', page: Farm },
  maps: { title: 'Maps', page: Maps },
  bag: { title: 'Bag', page: Bag },
  prices: { title: 'Prices', page: Prices },
  builds: { title: 'Builds', page: Builds },
  friends: { title: 'Friends', page: Friends },
  minigames: { title: 'Minigames', page: Minigames },
  setup: { title: 'Setup', page: Setup },
  nights: { title: 'Your nights', page: Nights, under: 'farm' },
  credits: { title: 'Credits', page: Credits, under: 'setup' },
};
const OVER: Record<string, ComponentType> = { bar: Bar, craft: Craft, say: Say, helper: Helper, marks: Marks };

function State() {
  const s = status.value;
  if (!s) return null;
  const say: Record<typeof s.state, [string, boolean]> = {
    ok: ['Reading the game. Everything\u2019s working.', false],
    closed: ['The game is closed.', false],
    starting: ['The game is open. Waiting for it to load.', false],
    'log-off': ['Enable Log is off. Nothing is being counted.', true],
    'sort-bag': ['Log in again in the game, or sort your bag once.', true],
    'no-game': ['Can\u2019t find the game.', true],
  };
  const [text, bad] = say[s.state];
  return <p class={`state ${bad ? 'look bold' : 'dust'}`} role="status">{text}</p>;
}

function NewVersion() {
  const u = update.value;
  if (!u || later.value === u.version) return null;
  return (
    <div class="note spread" role="status">
      <span>{NAME} {u.version} is ready. {u.notes} It closes, updates and opens again by itself.</span>
      <span class="row"><Do go={() => call('update.install')}>Update now</Do><button type="button" onClick={() => { later.value = u.version; }}>Later</button></span>
    </div>
  );
}

function Main({ at }: { at: string }) {
  const here = PAGES[at] ?? PAGES.farm;
  const main = here.under ?? (PAGES[at] ? at : 'farm');
  useEffect(() => { document.title = `${here.title} \u2013 ${NAME}`; scrollTo({ top: 0 }); }, [at]);
  const Page = here.page;
  return (
    <div class="frame">
      <header class="top"><Flame plain /><p class="name">{NAME}</p><State /></header>
      <div class="under">
        <nav class="menu" aria-label="Main">{Object.entries(PAGES).filter(([, p]) => !p.under).map(([k, p]) => <a key={k} href={`#/${k}`} aria-current={k === main ? 'page' : undefined}>{p.title}</a>)}</nav>
        <main class="page"><NewVersion /><Page /></main>
      </div>
    </div>
  );
}

function App() {
  const read = () => location.hash.replace(/^#\/?/, '').split('/');
  const [at, setAt] = useState(read);
  useEffect(() => {
    const f = () => setAt(read());
    addEventListener('hashchange', f);
    // It may have changed just before this listened.
    f();
    return () => removeEventListener('hashchange', f);
  }, []);
  const Over = at[0] === 'over' ? OVER[at[1]] : undefined;
  const set = settings.value;
  const text = !set ? 1 : at[1] === 'bar' ? set.bar.text : at[1] === 'craft' ? set.craft.text : at[1] === 'helper' || at[1] === 'marks' ? set.helpers.text : set.text;
  useEffect(() => { document.documentElement.style.setProperty('--text', String(text)); }, [text]);
  useEffect(() => { document.documentElement.classList.toggle('over', !!Over); document.documentElement.classList.toggle('main', !Over); }, [Over]);
  return Over ? <Over /> : <Main at={at[0] || 'farm'} />;
}

// Links to other sites open in your own browser.
if (inApp) {
  addEventListener('click', (e) => {
    const a = (e.target as HTMLElement).closest<HTMLAnchorElement>('a[href^="http"]');
    if (!a) return;
    e.preventDefault();
    void import('@tauri-apps/plugin-opener').then(({ openUrl }) => openUrl(a.href));
  });
}

if (!location.hash.startsWith('#/over/')) document.documentElement.classList.add('main');

start().then(
  () => {
    // Until it has worked once, the three steps come first.
    if (inApp && /^#\/farm$/.test(location.hash) && !status.value?.ready) location.hash = '#/setup';
    render(<App />, document.getElementById('app')!);
  },
  (e) => render(<main class="page"><h1>{NAME} couldn’t start</h1><p>{words(e)}</p></main>, document.getElementById('app')!),
);
