import type { ComponentChildren } from 'preact';
import { real } from './store';
import type { Shown } from './types';
import { count, fe } from './words';

const FE = 100300;

/** What stands for FE: its real picture once there is one, and a flame until then. `plain` is Hideout's own sign. */
export function Flame({ plain }: { plain?: boolean }) {
  const its = plain ? undefined : real(FE);
  if (its) return <img class="flame" src={its.src} alt="" />;
  return (
    <svg class="flame" viewBox="0 0 24 24" aria-hidden="true">
      <path fill={plain ? 'var(--look)' : '#E0303A'} d="M12.5 1c.9 5 6.5 6.6 6.5 13a7 7 0 0 1-14 0c0-2.7 1.2-4.5 2.7-6 .2 2.3 1 3.4 2.2 3.8C9.2 7.6 10.2 4 12.5 1z" />
      <path fill={plain ? 'var(--panel)' : '#FFB08A'} d="M12.3 11.5c.3 2.2 2.7 3 2.7 5.2a3 3 0 0 1-6 0c0-1.9 1.6-2.5 3.3-5.2z" />
    </svg>
  );
}

/** Our own drawings, one for each kind of thing. The game's pictures belong to its makers, so none comes with Hideout: it
 *  takes them from your own bag on the screen (crates/engine/src/things.rs). */
const PICTURES = {
  flame: <><path fill="#C41522" d="M33 4c3 14 17 18 17 34a18 18 0 0 1-36 0c0-7 3-12 8-16 0 6 2 9 6 10C24 22 27 12 33 4z" /><path fill="#F0423E" d="M33 4c3 14 17 18 17 34a18 18 0 0 1-9 15.5z" /><path fill="#FFC9A8" d="M32 32c1 6 7 8 7 14a7 7 0 0 1-14 0c0-5 4-7 7-14z" /></>,
  swirl: <><circle cx="32" cy="32" r="22" fill="#5B36B8" /><path fill="none" stroke="#E9DBFF" stroke-width="5" stroke-linecap="round" d="M18 36c2 8 14 12 22 6 7-6 5-17-3-19-7-2-13 5-9 11 2 4 8 3 9-1" /><path fill="#FFFFFF" d="M47 8l2 6 6 2-6 2-2 6-2-6-6-2 6-2z" /></>,
  coin: <><circle cx="32" cy="32" r="23" fill="#8A5A14" /><circle cx="32" cy="32" r="19" fill="#F0BC4E" /><path fill="#8A5A14" d="M32 17l4 10 11 1-8 7 3 11-10-6-10 6 3-11-8-7 11-1z" /></>,
  flask: <><path fill="#D9E6F2" d="M26 6h12v5h-2v10l12 24c3 6-1 12-7 12H23c-6 0-10-6-7-12l12-24V11h-2z" /><path fill="#9A3FD0" d="M23 36h18l5 11c2 4-1 7-5 7H23c-4 0-7-3-5-7z" /><circle cx="29" cy="45" r="2.5" fill="#F3DCFF" /><circle cx="36" cy="41" r="1.8" fill="#F3DCFF" /></>,
  crystals: <><path fill="#8FF0F5" d="M32 5l9 20-9 34-9-34z" /><path fill="#2CA7B8" d="M32 5l9 20-9 34z" /><path fill="#5CD5DF" d="M14 24l6 11-5 20-7-19z" /><path fill="#5CD5DF" d="M50 24l6 12-7 19-5-20z" /></>,
  compass: <><circle cx="32" cy="32" r="24" fill="#6E4420" /><circle cx="32" cy="32" r="19" fill="#F1E2C0" /><path fill="#C41522" d="M32 16l5 16h-10z" /><path fill="#3A4A58" d="M32 48l5-16h-10z" /><circle cx="32" cy="32" r="3" fill="#6E4420" /></>,
  beacon: <><path fill="#38485A" d="M22 58h20l-3-24h-14z" /><path fill="#5D7690" d="M32 58h10l-3-24h-7z" /><path fill="#BDF1FF" d="M32 4l10 14-10 16-10-16z" /><path fill="#6CC8EA" d="M32 4l10 14-10 16z" /></>,
  probe: <><path fill="#C9D3DE" d="M32 60l-9-22h18z" /><path fill="#7D8FA3" d="M32 60V38h9z" /><circle cx="32" cy="24" r="17" fill="#2E4A7A" /><circle cx="32" cy="24" r="11" fill="#8FC4FF" /><path fill="none" stroke="#E9F3FF" stroke-width="3" stroke-linecap="round" d="M27 21a7 7 0 0 1 6-4" /></>,
  scroll: <><path fill="#E9D5A8" d="M14 10h32v40a6 6 0 0 1-6 6H14z" /><path fill="#B48A45" d="M14 10a5 5 0 0 0-5 5v5h5zM46 50h8a8 8 0 0 1-8 6h-6a6 6 0 0 0 6-6z" /><path stroke="#8A6426" stroke-width="3" stroke-linecap="round" d="M21 21h18M21 30h18M21 39h11" /></>,
  slate: <><path fill="#EFC768" d="M32 4l22 13v26L32 56 10 43V17z" transform="translate(0 2)" /><path fill="#9C6F1D" d="M32 14l14 8v20l-14 8-14-8V22z" /><path fill="#FFE9B0" d="M32 21l8 11-8 11-8-11z" /></>,
  book: <><path fill="#5A3AA8" d="M12 8h34a6 6 0 0 1 6 6v42H18a6 6 0 0 1-6-6z" /><path fill="#E9E2FF" d="M18 48h34v8H18a4 4 0 0 1 0-8z" /><path fill="#D3C2FF" d="M32 15l4 9 9 4-9 4-4 9-4-9-9-4 9-4z" /></>,
  sword: <><path fill="#E8EDF2" d="M52 6L28 34l6 6L58 12V6z" /><path fill="#9DAAB8" d="M58 12L34 40l-3-3L58 6z" /><path fill="#C98F2B" d="M18 32l14 14-4 4-14-14z" /><path fill="#7A4B1C" d="M20 40l6 6-12 12-6-6z" /></>,
  heart: <><path fill="#8E1F3A" d="M32 56C12 42 7 32 10 21c3-10 16-11 22-2 6-9 19-8 22 2 3 11-2 21-22 35z" /><path fill="#D94A6A" d="M32 19c6-9 19-8 22 2 3 11-2 21-22 35z" /><path fill="none" stroke="#FFC2CF" stroke-width="3" stroke-linecap="round" d="M18 27c0-4 3-6 6-6" /></>,
  star: <><path fill="#FFE08A" d="M32 4l8 19 20 9-20 9-8 19-8-19-20-9 20-9z" /><path fill="#C98F2B" d="M32 4l8 19 20 9-20 9-8 19z" /><circle cx="32" cy="32" r="6" fill="#FFFFFF" /></>,
  prism: <><path fill="#D9D2F2" d="M32 6l26 46H6z" /><path fill="#8FC4FF" d="M32 6l26 46H32z" /><path fill="#FF9AC2" d="M32 24l12 22H20z" /></>,
  chain: <><path fill="none" stroke="#AEB6C0" stroke-width="8" d="M25 12h14a8 8 0 0 1 8 8v4a8 8 0 0 1-8 8H25a8 8 0 0 1-8-8v-4a8 8 0 0 1 8-8zM25 32h14a8 8 0 0 1 8 8v4a8 8 0 0 1-8 8H25a8 8 0 0 1-8-8v-4a8 8 0 0 1 8-8z" /></>,
  key: <><circle cx="21" cy="24" r="13" fill="none" stroke="#F0BC4E" stroke-width="7" /><path stroke="#F0BC4E" stroke-width="7" stroke-linecap="round" d="M31 33l22 22M44 46l7-7" /></>,
  pouch: <><path fill="#8A5A2B" d="M22 18h20c10 9 15 20 13 30-1 6-6 10-13 10H22c-7 0-12-4-13-10-2-10 3-21 13-30z" /><path fill="#5E3A17" d="M20 8c5 3 8-1 12 1s7 1 12-1l-4 12H24z" /><path stroke="#F0BC4E" stroke-width="4" stroke-linecap="round" d="M21 20h22" /></>,
};

type Color = 'pink' | 'gold-kind' | 'purple' | 'teal';
const KINDS: Record<string, [keyof typeof PICTURES, Color]> = {
  currency: ['flame', 'pink'], compass: ['compass', 'teal'], beacon: ['beacon', 'purple'], probe: ['probe', 'teal'], memory: ['scroll', 'gold-kind'], divinity: ['slate', 'gold-kind'],
  skill: ['book', 'purple'], legendary: ['sword', 'gold-kind'], gear: ['sword', 'teal'], organ: ['heart', 'pink'], destiny: ['star', 'gold-kind'], prism: ['prism', 'purple'], tartarus: ['chain', 'teal'], other: ['pouch', 'teal'],
};
/** Things without a kind of their own, by what they're called. */
const NAMES: [RegExp, keyof typeof PICTURES, Color][] = [
  [/elixir|potion|slurry|concoction/i, 'flask', 'purple'], [/^echo |token|medal|insignia/i, 'coin', 'gold-kind'], [/essence|dream|twin reflection/i, 'swirl', 'gold-kind'], [/ember|fuel/i, 'flame', 'pink'],
  [/\bkey\b/i, 'key', 'gold-kind'], [/letter|recipe|blueprint|invitation|edict|pages|intel/i, 'scroll', 'gold-kind'], [/resonance|crystal|shard|fragment|moonstone|fossil|core|dust/i, 'crystals', 'teal'], [/organ|heart|limb|nerve|suture/i, 'heart', 'pink'],
];
function looks(kind: string, name: string): [keyof typeof PICTURES, Color] {
  const named = NAMES.find(([r]) => r.test(name));
  return named && (kind === 'other' || /^echo /i.test(name)) ? [named[1], named[2]] : KINDS[kind] ?? KINDS.other;
}

/** Its picture alone, small, for in front of a name in a list. */
export function Picture({ id, kind, name }: { id: number; kind: string; name: string }) {
  const its = real(id);
  if (its) return <img class="pic" src={its.src} alt="" style={{ background: its.color }} />;
  const [picture, color] = looks(kind, name);
  return <svg class={`pic ${color}`} viewBox="0 0 64 64" aria-hidden="true">{PICTURES[picture]}</svg>;
}

/** A thing the way the trade house shows it: what it is, how many, and what they're worth together. */
export function Card({ of, children, open }: { of: Shown; children?: ComponentChildren; open?: () => void }) {
  const [picture, color] = looks(of.kind, of.name);
  const its = real(of.id);
  return (
    <li class={its ? 'thing real' : `thing ${color}`} style={its && { '--its': its.color }}>
      <div class="of">
        <span class="n">{count(of.n)}</span>
        {its ? <img src={its.src} alt="" /> : <svg viewBox="0 0 64 64" aria-hidden="true">{PICTURES[picture]}</svg>}
        {open ? <button type="button" onClick={open}>{of.name}</button> : <span>{of.name}</span>}
      </div>
      <p class="worth"><Flame />{fe(of.worth)}<span class="unseen"> FE</span></p>
      {children !== undefined && <p class="what">{children}</p>}
    </li>
  );
}

/** A number as big as there's room for, with the flame behind it. */
export function Big({ children, tone = '' }: { children: string; tone?: string }) {
  return <div class="room"><p class={`big ${tone}`} style={{ '--long': children.length }}><span>{children}</span><Flame /><span class="unseen"> FE</span></p></div>;
}
