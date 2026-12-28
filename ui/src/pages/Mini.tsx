import { Do } from '../parts';
import { change, settings, status } from '../store';

/** What the small one can show, in the order it shows it. */
const PARTS = [['tonight', 'Tonight'], ['hour', 'An hour'], ['minute', 'A minute in maps'], ['map', 'This map'], ['time', 'Map time'], ['maps', 'Maps'], ['drop', 'Last drop']] as const;

/** The mini window that counts along over the game: small, big or off, what it shows, and where it sits. A row in a list
    of settings. */
export function Mini({ help }: { help?: boolean }) {
  const set = settings.value;
  if (!set) return null;
  const { shown, big, at, show } = set.bar, now = !shown ? 'off' : big ? 'big' : 'small';
  const tick = (k: string, on: boolean) => void change({ bar: { show: PARTS.map(([p]) => p as string).filter((p) => (p === k ? on : show.includes(p))) } });
  return (
    <div>
      <span class={help ? '' : 'bold'}>Mini window</span>
      <span class="row" role="group" aria-label="Mini window">
        {([['small', 'Small'], ['big', 'Big'], ['off', 'Off']] as const).map(([k, t]) => <button key={k} type="button" aria-pressed={now === k} onClick={() => void change({ bar: { shown: k !== 'off', big: k === 'big' } })}>{t}</button>)}
      </span>
      <span class="why">{shown ? `It counts along ${at ? 'where you put it' : 'in the bottom left'} while the game is open, also with this window closed. Drag it wherever you like, and pull its corner to make it any size.` : 'It counts along on your screen while you play, so you don\u2019t need this window for it.'}</span>
      {now === 'small' && (
        <span class="row picks" role="group" aria-label="What the small one shows">
          {PARTS.map(([k, t]) => <label key={k}><input type="checkbox" checked={show.includes(k)} onChange={(e) => tick(k, e.currentTarget.checked)} />{t}</label>)}
        </span>
      )}
      {shown && at && <span class="row why"><Do class="small" go={() => change({ bar: { at: null } })}>Put it back in the bottom left</Do></span>}
      {shown && status.value?.fullscreen ? <span class="why look">The game started in fullscreen. If you can’t see it there, pick windowed fullscreen in the game’s settings.</span>
        : help && <span class="why">Can’t see it in the game? Pick windowed fullscreen in the game’s settings: nothing can show over real fullscreen.</span>}
    </div>
  );
}
