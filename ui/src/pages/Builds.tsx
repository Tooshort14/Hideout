import { useEffect, useState } from 'preact/hooks';
import { call, words } from '../bridge';
import { Dialog, Do, Sure, Tally } from '../parts';
import { act, builds, friends, settings } from '../store';
import type { BuildView, PieceView, Slot } from '../types';
import { SLOTS } from '../types';
import { count, huge, keys, some, whose } from '../words';
import { ShareBuild } from './Friends';

const todo = (cmd: string, args: object = {}) => act(cmd, args, 'builds');

/** The picture that was saved of a piece. */
export function Picture({ id, name }: { id: string; name: string }) {
  const [src, setSrc] = useState('');
  const [wrong, setWrong] = useState('');
  useEffect(() => { setSrc(''); call<string>('picture', { id }).then(setSrc, (e) => setWrong(words(e))); }, [id]);
  if (wrong) return <p class="dust">{wrong}</p>;
  return src ? <img src={src} alt={`Their ${name}, as saved from the game`} style={{ maxWidth: '100%', borderRadius: '4px', display: 'block' }} /> : null;
}

function Another({ close, first }: { close: () => void; first?: boolean }) {
  const [text, setText] = useState('');
  const [name, setName] = useState('');
  const [author, setAuthor] = useState('');
  const [code, setCode] = useState('');
  const list = builds.value?.list ?? [], current = builds.value?.current?.id;
  const body = (
    <>
      <section class="col">
        <h2>From a link</h2>
        <p class="dust">Works with build links from tlicompanion.com and codes that start with TOB1: from the TorchOfBuilding planner.</p>
        <textarea rows={2} aria-label="Build link or code" placeholder="Paste the link or code" value={text} onInput={(e) => setText(e.currentTarget.value)} />
        <div class="row"><Do class="main" disabled={!text.trim()} go={async () => { await todo('build.import', { text }); close(); }}>Copy this build</Do></div>
      </section>
      <section class="col">
        <h2>From inside the game</h2>
        <p class="dust">For builds you follow with the game’s own code. Name it here, then open it in the game and point at each of their pieces for a moment. Hideout saves them as you go.</p>
        <div class="row" style={{ flexWrap: 'nowrap' }}>
          <input type="text" aria-label="Build name" placeholder="Build name" value={name} onInput={(e) => setName(e.currentTarget.value)} style={{ flex: '1 1 0' }} />
          <input type="text" aria-label="Who made it" placeholder="Who made it" value={author} onInput={(e) => setAuthor(e.currentTarget.value)} style={{ flex: '1 1 0' }} />
        </div>
        <input type="text" aria-label="Game code, if you want to keep it here" placeholder="Game code, if you want to keep it here" value={code} onInput={(e) => setCode(e.currentTarget.value)} />
        <div class="row"><Do class="main" disabled={!name.trim()} go={async () => { await todo('build.new', { name, author, code }); close(); }}>Start saving their gear</Do></div>
      </section>
      {list.length > (first ? 0 : 1) && (
        <section class="col">
          <h2>Ones you saved before</h2>
          <div class="lines">{list.filter((b) => b.id !== current).map((b) => <p key={b.id} style={{ alignItems: 'center' }}><span>{whose(b.author, b.name)}</span><Do class="small" go={async () => { await todo('build.pick', { id: b.id }); close(); }}>Copy</Do></p>)}</div>
        </section>
      )}
    </>
  );
  return first ? <div class="col" style={{ gap: '1.6rem', maxWidth: '40rem' }}>{body}</div> : <Dialog title="Copy another build" close={close}>{body}</Dialog>;
}

function Edit({ b, p, close }: { b: BuildView; p: PieceView; close: () => void }) {
  const [name, setName] = useState(p.name ?? '');
  const [lines, setLines] = useState(p.lines.map((l) => l.text).join('\n'));
  return (
    <Dialog title={`Their ${p.slot.toLowerCase()}`} close={close}>
      {p.picture && <Picture id={p.picture} name={p.slot.toLowerCase()} />}
      <label class="col">Name<input type="text" value={name} onInput={(e) => setName(e.currentTarget.value)} /></label>
      <label class="col">Lines, one on each row<textarea rows={Math.max(5, p.lines.length + 1)} value={lines} onInput={(e) => setLines(e.currentTarget.value)} /></label>
      <div class="row"><Do class="main" go={async () => { await todo('piece.set', { to: 'theirs', slot: p.slot, name, lines }); close(); }}>Save changes</Do></div>
      {p.mine && <p class="dust">Yours is {p.mine.name || 'saved'}, with {some(p.mine.lines.length, 'line')}. <Do class="small" go={() => todo('piece.remove', { to: 'mine', slot: p.mine!.slot })}>Forget mine</Do></p>}
      <div class="row">
        <label class="row">It belongs in<select value={p.slot} onChange={async (e) => { await todo('piece.move', { from: p.slot, slot: e.currentTarget.value }); close(); }}>{SLOTS.map((s) => <option key={s}>{s}</option>)}</select></label>
        <Sure ask={`Remove it from ${whose(b.author, b.name)}?`} yes="Remove" go={async () => { await todo('piece.remove', { to: 'theirs', slot: p.slot }); close(); }}>Remove this piece</Sure>
      </div>
    </Dialog>
  );
}

function Rename({ b, close }: { b: BuildView; close: () => void }) {
  const [name, setName] = useState(b.name);
  const [author, setAuthor] = useState(b.author);
  const [code, setCode] = useState(b.gameCode);
  return (
    <Dialog title="This build" close={close}>
      <label class="col">Name<input type="text" value={name} onInput={(e) => setName(e.currentTarget.value)} /></label>
      <label class="col">Who made it<input type="text" value={author} onInput={(e) => setAuthor(e.currentTarget.value)} /></label>
      <label class="col">Game code<input type="text" value={code} onInput={(e) => setCode(e.currentTarget.value)} /></label>
      <div class="row">
        <Do class="main" disabled={!name.trim()} go={async () => { await todo('build.change', { id: b.id, name, author, code }); close(); }}>Save changes</Do>
        <Sure ask="Delete this build for good?" yes="Delete" go={async () => { await todo('build.delete', { id: b.id }); close(); }}>Delete this build</Sure>
      </div>
    </Dialog>
  );
}

function CopyCode({ code }: { code: string }) {
  const [copied, setCopied] = useState(false);
  return <Do go={async () => { await navigator.clipboard.writeText(code); setCopied(true); setTimeout(() => setCopied(false), 2500); }}>{copied ? 'Copied' : 'Copy game code'}</Do>;
}

function Row({ p, edit }: { p: PieceView; edit: () => void }) {
  const done = p.all > 0 && p.done === p.all;
  return (
    <tr>
      <th class="l" scope="row"><button type="button" class="plain" onClick={edit} title="Look at it or change it">{p.slot}</button></th>
      <td class="l"><span class="row" style={{ gap: '.7rem', flexWrap: 'nowrap' }}><Tally done={p.done} all={p.all} /><span style={{ whiteSpace: 'nowrap' }}>{count(p.done)} of {count(p.all)}</span></span></td>
      <td class={`l ${done ? 'gain bold' : ''}`}>{p.all === 0 ? <span class="dust">Only a picture</span> : done ? 'Nothing, this one’s done' : `${p.missing.slice(0, 3).join(', ')}${p.missing.length > 3 ? `, and ${p.missing.length - 3} more` : ''}`}
        {p.part && <span class="look" style={{ display: 'block', fontWeight: 400 }}>Not all of it is saved yet. In the game, click it and scroll down.</span>}</td>
      <td>{!done && <Do class="main small" go={async () => { await todo('craft.slot', { slot: p.slot }); await todo('craft.show', { on: true }); }}>Craft it</Do>}</td>
    </tr>
  );
}

/** What you saved of your own gear, also before there's a build to hold it against. */
function Mine() {
  const mine = builds.value?.mine ?? [], known = builds.value?.known, save = keys(settings.value?.keys.savePiece ?? '');
  if (!mine.length) return null;
  return (
    <section class="col" aria-labelledby="mine">
      <h2 id="mine">Your own gear</h2>
      <p class="dust" style={{ maxWidth: '44rem' }}>{known ? `What you wear fills itself in each time you log in to the game. For a piece you’re still crafting, point at it and press ${save}.` : `To add a piece or bring it up to date, point at it in the game and press ${save}.`}</p>
      <div class="wide">
        <table class="roomy tight">
          <thead><tr><th class="l" scope="col">Piece</th><th class="l" scope="col">What it has</th><th><span class="unseen">Forget</span></th></tr></thead>
          <tbody>{mine.map((p) => (
            <tr key={p.slot}>
              <th class="l" scope="row">{p.slot}</th>
              <td class="l">{p.name && <p class="bold">{p.name}</p>}<p class="dust">{p.lines.map((l, i) => <span key={i} style={{ whiteSpace: 'nowrap' }}>{l.replace(/\.$/, '')}{i < p.lines.length - 1 ? ', ' : ''}</span>).flatMap((l) => [l, ' '])}</p></td>
              <td><span class="late"><Do class="small" aria-label={`Forget your ${p.slot.toLowerCase()}`} go={() => todo('piece.remove', { to: 'mine', slot: p.slot })}>Forget</Do></span></td>
            </tr>
          ))}</tbody>
        </table>
      </div>
    </section>
  );
}

export function Builds() {
  const [open, setOpen] = useState<'another' | 'rename' | 'share' | Slot | null>(null);
  const v = builds.value, set = settings.value;
  if (!v || !set) return null;
  const b = v.current, close = () => setOpen(null);
  if (!b) return <><h1>Copy a build</h1><p style={{ fontSize: '1.1rem', maxWidth: '40rem' }}>Hideout keeps their gear next to the crafter while you craft, and ticks off the lines you already have.</p><Another first close={close} /><Mine /></>;
  const piece = b.pieces.find((p) => p.slot === open);
  return (
    <>
      <div class="spread">
        <h1>Copying {whose(b.author, b.name)}</h1>
        <div class="row">{b.gameCode && <CopyCode code={b.gameCode} />}{friends.value?.group && b.pieces.length > 0 && <button type="button" onClick={() => setOpen('share')}>Share</button>}<button type="button" onClick={() => setOpen('rename')}>Change</button><button type="button" onClick={() => setOpen('another')}>Copy another build</button></div>
      </div>
      {v.saving && (
        <div class="note spread"><span>Saving their gear, {count(b.pieces.length)} of {count(b.whole)}. Open their build in the game and point at each piece for a moment. If nothing happens, press {keys(set.keys.savePiece)}.</span><Do class="dark" go={() => todo('build.saving', { on: false })}>I’m done</Do></div>
      )}
      {b.pieces.length > 0 && (
        <div class="facts">
          <p><span class="dust">Gear lines you have</span><span class="n">{count(b.have)} of {count(b.all)}</span></p>
          {b.damage !== null && <p><span class="dust">Damage in their planner</span><span class="n">{huge(b.damage)}</span></p>}
          {b.hero && <p><span class="dust">Hero</span><span class="n">{b.hero}{b.level ? `, level ${b.level}` : ''}</span></p>}
        </div>
      )}
      {b.pieces.length > 0 && (
        <div class="wide">
          <table class="roomy tight">
            <thead><tr><th class="l" scope="col">Piece</th><th class="l" scope="col">Done</th><th class="l" scope="col">Still missing</th><th><span class="unseen">Craft</span></th></tr></thead>
            <tbody>{b.pieces.map((p) => <Row key={p.slot} p={p} edit={() => setOpen(p.slot)} />)}</tbody>
          </table>
        </div>
      )}
      {!v.saving && b.empty.length > 0 && <p class="dust">Not in this build yet: {b.empty.join(', ').toLowerCase()}. <Do class="small" go={() => todo('build.saving', { on: true })}>Save {b.empty.length > 1 || b.empty[0] === 'Gloves' || b.empty[0] === 'Boots' ? 'them' : 'it'} from the game</Do></p>}
      {!v.saving && b.pieces.length > 0 && !v.mine.length && <p class="dust" style={{ maxWidth: '44rem' }}>{v.known ? 'What you wear is ticked off by itself once you log in to the game.' : <>To tick off what you have, point at your own piece in the game and press {keys(set.keys.savePiece)}.</>} You can also tick lines by hand in the crafting window.</p>}
      <Mine />
      {b.link && <p class="dust">From <a href={b.link} target="_blank" rel="noreferrer">{b.link.replace('https://', '')}</a></p>}
      {open === 'another' && <Another close={close} />}
      {open === 'share' && <ShareBuild first={b.id} close={close} />}
      {open === 'rename' && <Rename b={b} close={close} />}
      {piece && <Edit b={b} p={piece} close={close} />}
    </>
  );
}
