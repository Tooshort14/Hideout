import { useEffect, useId, useLayoutEffect, useRef, useState } from 'preact/hooks';
import { call, words } from '../bridge';
import { Dialog } from '../parts';
import type { History, Season } from '../types';
import { because, each, sell } from '../words';

/** A run of days without a price this long is a hole in the line. */
const HOLE = 4;

const mark = new Intl.NumberFormat('en-US', { maximumSignificantDigits: 3 });

const middle = (v: number[]) => [...v].sort((a, b) => a - b)[Math.floor(v.length / 2)]!;

/** The top of the scale and its steps. One odd day doesn't squash all the others. */
function scale(seasons: Season[]): number[] {
  const most = Math.max(...seasons.map((s) => Math.max(...s.points.map((_, i) => middle(s.points.slice(Math.max(0, i - 1), i + 2).map((p) => p[1])))))) * 1.08;
  const rough = most / 3, size = 10 ** Math.floor(Math.log10(rough));
  const step = [1, 2, 2.5, 5, 10].map((n) => n * size).find((n) => n >= rough * 0.999)!;
  return Array.from({ length: Math.ceil(most / step - 0.001) + 1 }, (_, i) => i * step);
}

function days(last: number): number[] {
  const step = [5, 10, 20, 30, 50].find((s) => last / s <= 6) ?? 100;
  return [1, ...Array.from({ length: Math.floor(last / step) }, (_, i) => (i + 1) * step)];
}

/** One season as a line with a gap where nobody looked for days. */
function line(points: [number, number][], x: (day: number) => number, y: (price: number) => number): string {
  return points.map(([d, p], i) => {
    const alone = i === 0 || d - points[i - 1]![0] > HOLE;
    return `${alone ? 'M' : 'L'}${x(d).toFixed(1)} ${y(p).toFixed(1)}${alone ? 'h0' : ''}`;
  }).join('');
}

/** The room under that line, down to `floor`, a piece for each stretch without a gap. */
function area(points: [number, number][], x: (day: number) => number, y: (price: number) => number, floor: number): string {
  const parts: [number, number][][] = [];
  points.forEach((p, i) => { if (i === 0 || p[0] - points[i - 1]![0] > HOLE) parts.push([]); parts.at(-1)!.push(p); });
  return parts.map((s) => `M${x(s[0]![0]).toFixed(1)} ${floor}${s.map(([d, p]) => `L${x(d).toFixed(1)} ${y(p).toFixed(1)}`).join('')}L${x(s.at(-1)![0]).toFixed(1)} ${floor}Z`).join('');
}

/** What it cost on a day, where the line is. None in its holes, and none on days still to come. */
function price(s: Season, day: number): number | null {
  const before = s.points.filter(([d]) => d <= day).at(-1), after = s.points.find(([d]) => d >= day);
  if (!before || !after || after[0] - before[0] > HOLE) return null;
  return before === after ? before[1] : before[1] + ((after[1] - before[1]) * (day - before[0])) / (after[0] - before[0]);
}

function Chart({ h, low }: { h: History; low?: boolean }) {
  const id = useId();
  const box = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState<{ w: number; rem: number } | null>(null);
  const [at, setAt] = useState<number | null>(null);
  useLayoutEffect(() => {
    const look = () => box.current && setSize({ w: box.current.clientWidth, rem: parseFloat(getComputedStyle(document.documentElement).fontSize) });
    look();
    const o = new ResizeObserver(look);
    o.observe(box.current!);
    return () => o.disconnect();
  }, []);
  // The one that's on comes last, so its line is on top.
  const seasons = h.seasons.slice(-3);
  const on = seasons.find((s) => s.now);
  const name = (s: Season) => (s.now ? 'This season' : on && s.season === on.season - 1 ? 'Last season' : `Season ${s.season}`);
  const last = Math.max(h.today ?? 0, 14, ...seasons.map((s) => s.points.at(-1)![0]));
  const day = at ?? Math.min(h.today ?? last, last);
  const steps = scale(seasons), top = steps.at(-1)!;
  const said = seasons.map((s) => ({ s, p: price(s, day) })).reverse();
  const w = size?.w ?? 0, rem = size?.rem ?? 18;
  const tall = (low ? 9 : 12.5) * rem, up = 0.8 * rem, down = 1.7 * rem, left = (Math.max(...steps.map((s) => mark.format(s).length)) * 0.52 + 0.7) * rem, right = 0.7 * rem;
  const x = (d: number) => left + ((d - 1) / Math.max(1, last - 1)) * (w - left - right);
  const y = (p: number) => up + (1 - p / top) * (tall - up - down);
  const follow = (e: { clientX: number; currentTarget: Element }) => {
    const r = e.currentTarget.getBoundingClientRect();
    setAt(Math.min(last, Math.max(1, Math.round(1 + ((e.clientX - r.left - left) / (w - left - right)) * (last - 1)))));
  };
  return (
    <div class="chart" ref={box}>
      <div class="key">
        <p class="bold">Day {day}{day === h.today ? ', today' : ''}</p>
        {said.map(({ s, p }) => <p key={s.season}><i class={s.now ? 'now' : ''} /><span class="dust">{name(s)}</span> <b>{p === null ? 'no price' : `${each(p)} FE`}</b></p>)}
      </div>
      <input class="unseen" type="range" min={1} max={last} value={day} aria-label="Day of the season"
        aria-valuetext={`Day ${day}. ${said.map(({ s, p }) => `${name(s)}: ${p === null ? 'no price' : `${each(p)} FE`}`).join(', ')}`}
        onInput={(e) => setAt(Number(e.currentTarget.value))} onBlur={() => setAt(null)} />
      {size && (
        <svg width={w} height={tall} aria-hidden="true" onPointerMove={follow} onPointerDown={follow} onPointerLeave={() => setAt(null)}>
          <defs><clipPath id={`plot${id}`}><rect x={left - 4} y={0} width={w - left + 4} height={tall - down + 3} /></clipPath></defs>
          {steps.map((s) => <g key={s}><line x1={left} x2={w - right} y1={y(s)} y2={y(s)} class={s ? 'grid' : 'base'} /><text x={left - 0.45 * rem} y={y(s) + 0.3 * rem} text-anchor="end">{mark.format(s)}</text></g>)}
          {days(last).map((d, i, all) => (i > 0 && i < all.length - 1 && x(d) - x(1) < 3 * rem ? null : <text key={d} x={x(d)} y={tall - 0.35 * rem} text-anchor={i ? 'middle' : 'start'}>{i ? d : 'Day 1'}</text>))}
          <line x1={x(day)} x2={x(day)} y1={up * 0.4} y2={tall - down} class="at" />
          <g clip-path={`url(#plot${id})`}>
            {on && <path class="area" d={area(on.points, x, y, tall - down)} />}
            {seasons.map((s) => <path key={s.season} d={line(s.points, x, y)} class={s.now ? 'now' : ''} />)}
            {said.map(({ s, p }) => p !== null && <circle key={s.season} cx={x(day)} cy={y(p)} r={s.now ? 5 : 4} class={s.now ? 'now' : ''} />)}
          </g>
        </svg>
      )}
    </div>
  );
}

/** When it was worth the most: last season, or this one while that's all there is. */
function best(h: History): string {
  const s = h.seasons.filter((x) => !x.now).at(-1) ?? h.seasons.at(-1);
  if (!s?.best) return '';
  // Without ever having reached the price site, nobody knows which season it is.
  const when = s.now ? 'So far it' : h.tip?.seasons ? 'It' : h.today === null ? `In season ${s.season} it` : 'Last season it';
  return `${when} was worth the most around day ${s.best[0]}: ${each(s.best[1])} FE.`;
}

/** What the price of one thing did, once it's here. */
function useHistory(id: number) {
  const [h, setH] = useState<History | null>(null);
  const [wrong, setWrong] = useState('');
  useEffect(() => {
    let on = true;
    call<History>('price.history', { id }).then((v) => { if (on) setH(v); }, (e) => { if (on) setWrong(words(e)); });
    return () => { on = false; };
  }, [id]);
  return { h, wrong };
}

/** How the price of one thing went over the season, this one and the ones before. */
export function PriceHistory({ id, name, close }: { id: number; name: string; close: () => void }) {
  const { h, wrong } = useHistory(id);
  return (
    <Dialog title={name} close={close}>
      {wrong ? <p>{wrong}</p> : !h ? <p class="dust" role="status">Looking up its prices…</p> : (
        <>
          <p>{h.tip && <><b class={h.tip.sell ? 'look' : 'gain'}>{h.tip.sell ? sell(h.tip, h.today) : 'Keep'}.</b> {because(h.tip, h.today)} </>}{best(h)}</p>
          <Chart h={h} />
          <p class="dust">Prices: <a href="https://tlicompanion.com" target="_blank" rel="noreferrer">tlicompanion.com</a></p>
        </>
      )}
    </Dialog>
  );
}

/** The same on the page itself, for what matters the most right now. */
export function PriceBox({ id, name }: { id: number; name: string }) {
  const { h } = useHistory(id);
  return (
    <section class="box wideish side">
      <div class="cap"><h2>{name}</h2></div>
      <div class="in">{h ? <Chart h={h} low /> : <p class="dust">Looking up its prices…</p>}</div>
    </section>
  );
}
