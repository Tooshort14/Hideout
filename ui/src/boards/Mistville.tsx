import { useState } from 'preact/hooks';
import { Do, Sure } from '../parts';
import { act } from '../store';
import type { MistDay, Spot } from '../types';
import { Say } from './Say';
import { Steps } from './Steps';

const todo = (cmd: string, args: object = {}) => act(cmd, args, 'minigame');
const SPOTS: [Spot, string][] = [['open', 'Open'], ['tower', 'Clock Tower'], ['sanatorium', 'Sanatorium'], ['ruins', 'Ruins'], ['stele', 'Stele'], ['anxiety', 'Anxiety stele'], ['blindness', 'Blindness stele']];
const name = (s: Spot | 'start' | null) => (s === 'start' ? 'You woke up here' : SPOTS.find(([k]) => k === s)?.[1] ?? '');

export function Mistville({ d }: { d: MistDay }) {
  const [brush, setBrush] = useState<Spot | 'start'>('open');
  const set = (args: object) => todo('mistville.set', args);
  const put = (cell: number, now: Spot | 'start' | null) => {
    if (brush === 'start') return set({ start: cell });
    if (now === 'start') return Promise.resolve();
    // Steles are seen, not explored: only opening a cell costs Sanity.
    return todo('mistville.cell', { cell, spot: now === brush ? null : brush, paid: !['stele', 'anxiety', 'blindness'].includes(brush) });
  };
  const at = (i: number) => `${'ABCDE'[Math.floor(i / 5)]}${(i % 5) + 1}`;
  const there = d.grid.some((c) => c.spot === 'tower');
  return (
    <>
      <Say a={d.advice} />
      <div class="mist-board" role="group" aria-label="The board. Click a cell to put on it what you picked below.">
        {d.grid.map((c, i) => (
          <button key={i} type="button" class={`${c.spot ? 'known' : ''} ${c.pick ? 'to' : ''}`} aria-label={`${at(i)}: ${name(c.spot) || (c.finish != null ? `${Math.round(c.finish * 100)}% to finish the day this way` : 'closed')}`} onClick={() => void put(i, c.spot)}>
            <small>{at(i)}{c.maybe && !c.spot ? ' tower?' : ''}</small><span>{c.spot ? (c.spot === 'start' ? 'Start' : name(c.spot)) : c.finish != null ? `${Math.round(c.finish * 100)}%` : ''}</span>
          </button>
        ))}
      </div>
      <p class="dust">The numbers say how often you still finish the day if you open that cell next.</p>
      <div class="brush" role="group" aria-label="What to put on the board"><div class="row">
        {SPOTS.map(([k, t]) => <button key={k} type="button" aria-pressed={brush === k} onClick={() => setBrush(k)}>{t}</button>)}
        <button type="button" aria-pressed={brush === 'start'} onClick={() => setBrush('start')}>Where I woke up</button>
      </div></div>
      <div class="row" style={{ gap: '.6rem 1.4rem' }}>
        <Steps name="Sanity" value={d.sanity} low={0} high={d.most} leap={10} set={(sanity) => set({ sanity })} />
        <Steps name="Most" value={d.most} low={20} high={400} by={10} set={(most) => set({ most })} />
        <Steps name="Day" value={d.day} low={1} high={15} set={(day) => set({ day })} />
        <Steps name="Exploring costs" value={d.cost ?? d.usual} low={0} high={200} set={(cost) => set({ cost: cost === d.usual ? null : cost })} />
      </div>
      <div class="row">{there && d.day < 15 && <Do class="main" go={() => todo('mistville.next')}>I went in, next day</Do>}<Sure ask="Start a new run from day 1?" yes="New run" go={() => todo('mistville.new')}>New run</Sure></div>
    </>
  );
}
