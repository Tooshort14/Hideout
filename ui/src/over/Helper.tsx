import { Arcana } from '../boards/Arcana';
import { Mistville } from '../boards/Mistville';
import { Choices, Say } from '../boards/Say';
import { Do } from '../parts';
import { act, minigame, settings } from '../store';
import { drag, fits, useFit } from './fit';

const todo = (cmd: string, args: object = {}) => act(cmd, args, 'minigame');

/** The small window next to a minigame. */
export function Helper() {
  const ref = useFit<HTMLDivElement>();
  const m = minigame.value, set = settings.value;
  if (!m.shown || !set) return <div ref={ref} />;
  const byHand = m.path || m.day, a = m.advice;
  return (
    <div ref={ref} class={`panel helper ${byHand ? 'wide' : ''} ${m.busy ? 'busy' : ''}`} style={fits}>
      <div class="spread grab" style={{ flexWrap: 'nowrap' }} onMouseDown={(e) => void drag(e)}>
        <h2 class="dust">{m.name}</h2>
        <Do class="small" go={() => todo('minigame.close')}>Hide</Do>
      </div>
      {m.path && <Arcana p={m.path} />}
      {m.day && <Mistville d={m.day} />}
      {!byHand && (
        <>
          {m.trouble ? <p class="note">{m.trouble}</p> : a ? <><Say a={a} /><Choices a={a} /></> : <h1>{m.busy ? 'Working it out' : 'Looking at your screen'}</h1>}
          {a?.ask === 'days' && <div class="days" role="group" aria-label="Days left">{Array.from({ length: 21 }, (_, d) => <Do key={d} aria-label={`${d} days left`} go={() => todo('tartarus.days', { days: d })}>{d}</Do>)}</div>}
          <div class="row"><Do go={() => todo('minigame.look')}>Look again</Do>{m.game === 'voidSea' && <Do go={() => todo('sea.new')}>New run</Do>}</div>
        </>
      )}
    </div>
  );
}
