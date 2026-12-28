/** Numbers and times the way people say them. */
import type { Tip } from './types';

const round = new Intl.NumberFormat('en-US', { maximumFractionDigits: 0 });
const tenth = new Intl.NumberFormat('en-US', { minimumFractionDigits: 1, maximumFractionDigits: 1 });
const tiny = new Intl.NumberFormat('en-US', { maximumSignificantDigits: 2 });

/** FE: whole from 100 up, one decimal below. */
export function fe(n: number): string {
  const a = Math.abs(n);
  const s = a >= 99.95 ? round.format(a) : tenth.format(a);
  return n < 0 && s !== '0.0' ? `\u2212${s}` : s;
}

/** The price of one: small ones keep the digits that matter, so it never says 0.0 for something worth a little. */
export const each = (n: number): string => (n >= 0.95 || n === 0 ? fe(n) : tiny.format(n));

/** The same with its sign, for profits. */
export const gain = (n: number): string => (n >= 0 && fe(n) !== '0.0' ? `+${fe(n)}` : fe(n));

/** The colour that goes with it. Even is neither a gain nor a cost. */
export const tone = (n: number): string => (fe(n) === '0.0' ? '' : n < 0 ? 'cost' : 'gain');

export const count = (n: number): string => round.format(n);

/** Whole FE, for boards where small change doesn't matter. */
export const whole = (n: number): string => { const r = Math.round(n); return r < 0 ? `\u2212${count(-r)}` : count(r || 0); };

/** The same for tight places: 12,345 is 12.3k. */
export const tight = (n: number): string => (Math.abs(n) >= 9999.5 ? `${n < 0 ? '\u2212' : ''}${tenth.format(Math.abs(n) / 1000)}k` : whole(n));

export const some = (n: number, one: string, many = `${one}s`): string => `${round.format(n)} ${n === 1 ? one : many}`;

/** 2:48, or 1:02:48. */
export function timer(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  const two = (n: number) => String(n).padStart(2, '0');
  const h = Math.floor(s / 3600);
  return h ? `${h}:${two(Math.floor(s / 60) % 60)}:${two(s % 60)}` : `${Math.floor(s / 60)}:${two(s % 60)}`;
}

/** 1 hour 46 minutes. */
export function spell(ms: number): string {
  const m = Math.floor(ms / 60_000);
  const h = Math.floor(m / 60);
  if (!m) return 'less than a minute';
  return [h && some(h, 'hour'), m % 60 && some(m % 60, 'minute')].filter(Boolean).join(' ');
}

/** "about 3 minutes", "about 40 seconds". */
export function about(ms: number): string {
  return ms < 90_000 ? `about ${some(Math.max(5, Math.round(ms / 5000) * 5), 'second')}` : `about ${some(Math.round(ms / 60_000), 'minute')}`;
}

export function ago(ms: number): string {
  const m = Math.floor(ms / 60_000);
  if (m < 1) return 'just now';
  if (m < 60) return `${some(m, 'minute')} old`;
  const h = Math.floor(m / 60);
  return h < 48 ? `${some(h, 'hour')} old` : `${some(Math.floor(h / 24), 'day')} old`;
}

/** Tonight, or Today when it's still light out. Once a night has passed over it, it's neither: a new day starts at six. */
export function tonight(start: number): string {
  const day = (at: number) => new Date(at - 6 * 3_600_000).toDateString();
  const h = new Date(start).getHours(), late = h >= 17 || h < 6;
  if (day(start) !== day(Date.now())) return late ? 'Since last night' : 'Since yesterday';
  return late ? 'Tonight' : 'Today';
}

export function night(start: number): string {
  const d = new Date(start);
  const day = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const days = Math.round((day(new Date()) - day(d)) / 86_400_000);
  if (days === 0) return 'Earlier today';
  if (days === 1) return 'Yesterday';
  if (days < 7) return d.toLocaleDateString('en-US', { weekday: 'long' });
  return d.toLocaleDateString('en-US', { month: 'short', day: 'numeric', year: d.getFullYear() === new Date().getFullYear() ? undefined : 'numeric' });
}

/** "Up 14%", "Down 2%", or nothing when it hardly moved or nobody knows. */
export function trend(change: number | null): { text: string; up: boolean } | null {
  if (change === null) return null;
  const p = Math.round(Math.abs(change) * 100);
  return p < 1 ? null : { text: `${change > 0 ? 'Up' : 'Down'} ${p}%`, up: change > 0 };
}

/** January 14. */
export const date = (at: number): string => new Date(at).toLocaleDateString('en-US', { month: 'long', day: 'numeric' });

const lost = (t: Tip): string => `${Math.round(Math.abs(t.change) * 100)}%`;

/** Sell, or by when: nobody wrote prices down in the first days of the last season. */
export const sell = (t: Tip, today: number | null): string => (today !== null && t.day > today ? `Sell by day ${t.day}` : 'Sell');

/** What a tip to sell or keep something rests on. */
export function because(t: Tip, today: number | null): string {
  if (!t.seasons) return `It lost ${lost(t)} in the last two weeks.`;
  const then = t.seasons === 1 ? 'Last season' : `In the last ${t.seasons} seasons`;
  if (!t.sell) return `${then} it was worth ${lost(t)} more around day ${t.day}.`;
  return `${then} it lost ${lost(t)} in the two weeks after ${t.day === today ? 'this day' : `day ${t.day}`}.`;
}

/** What keeping it costs you, if it goes like last season. */
export const loses = (t: Tip, worth: number): string => (t.seasons ? `about ${whole(Math.max(1, -worth * t.change))} FE less in two weeks` : `down ${lost(t)} in two weeks`);

/** Beacons, compasses...: what to call the things that are running low. */
export function kind(k: string, n: number, name: string): string {
  const word = { beacon: ['beacon', 'beacons'], compass: ['compass', 'compasses'], probe: ['probe', 'probes'] }[k];
  return word ? `${count(n)} ${word[n === 1 ? 0 : 1]}` : `${count(n)} ${name}`;
}

/** 619 trillion. */
export function huge(n: number): string {
  for (const [size, word] of [[1e15, 'quadrillion'], [1e12, 'trillion'], [1e9, 'billion'], [1e6, 'million']] as const) {
    if (n >= size) { const v = n / size; return `${v >= 100 ? round.format(v) : tenth.format(v).replace(/\.0$/, '')} ${word}`; }
  }
  return round.format(n);
}

/** Moose's Frost Spike, or just the name when nobody signed it. */
export const whose = (author: string, name: string): string => (author ? `${author}${/s$/i.test(author) ? '\u2019' : '\u2019s'} ${name}` : name);

export const keys = (k: string): string => k.replaceAll('+', ' + ');
