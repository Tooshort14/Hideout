import { said } from '../store';
import { useFit } from './fit';

/** A short message over the game, like "Saved their gloves, 7 lines". */
export function Say() {
  const ref = useFit<HTMLDivElement>();
  const s = said.value;
  return <div ref={ref} class="saying" style={{ width: 'max-content', maxWidth: '34rem' }} role="status">{s && <p class={s.good ? 'good' : 'bad'}>{s.text}</p>}</div>;
}
