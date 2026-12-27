import { useState } from 'preact/hooks';
import { call } from '../bridge';
import { NAME, SOURCE } from '../name';
import { Do } from '../parts';

const PARTS: [string, string, string, string][] = [
  ['tli-tracker', 'ArtemNA', 'https://github.com/ArtemNA/tli-tracker', 'How the game’s log is written, and part of the item names'],
  ['TLI Companion', '', 'https://tlicompanion.com', 'Shared prices, item names and build links'],
  ['vorax-solver-rs', 'DinoRaos, tidewarden and Moebing', 'https://github.com/DinoRaos/vorax-solver-rs', 'The Vorax helper and how the game’s window is read'],
  ['Warden', 'arcasti', 'https://github.com/arcasti/tli-warden', 'The Tartarus helper'],
  ['TLI Blessing Helper', 'Apheliops', 'https://github.com/Apheliops/TLI-Blessing', 'How the Void Sea’s drops are worked out'],
  ['SmartTorch', 'lauhinsnsd-dotcom', 'https://github.com/lauhinsnsd-dotcom/SmartTorch', 'The numbers a Void Sea Whisper can have'],
  ['Atkinson Hyperlegible Next', 'Braille Institute', 'https://www.brailleinstitute.org/freefont/', 'The letters you’re reading'],
];

export function Credits() {
  const [all, setAll] = useState('');
  return (
    <>
      <div class="spread"><h1>Who made the parts of this</h1><a href="#/setup">Back to Setup</a></div>
      <p style={{ maxWidth: '40rem' }}>{NAME} is made for a group of friends and stands on work that others gave away. It isn’t made or approved by XD, the makers of Torchlight: Infinite. The game’s names belong to them.</p>
      <ul class="lines">
        {PARTS.map(([name, who, url, what]) => <li key={name}><span><a href={url} target="_blank" rel="noreferrer">{name}</a>{who && ` by ${who}`}</span><span class="dust" style={{ textAlign: 'right' }}>{what}</span></li>)}
      </ul>
      <p style={{ maxWidth: '40rem' }}>{NAME} itself is free software under the GPL-3.0 licence: anyone who gets the app may also have its source code. {SOURCE ? <a href={SOURCE} target="_blank" rel="noreferrer">Get it here</a> : 'Ask the friend who gave you the app.'}</p>
      <p style={{ maxWidth: '40rem' }}>It only reads the game’s log, the lists the game saves, and your screen: when you ask it to, and in the crafter while you copy a build. It never clicks, types or changes anything in the game.</p>
      {all ? <pre class="licences" tabIndex={0} aria-label="All licences">{all}</pre> : <div class="row"><Do go={async () => setAll(await call<string>('licences'))}>Show all the licences</Do></div>}
    </>
  );
}
