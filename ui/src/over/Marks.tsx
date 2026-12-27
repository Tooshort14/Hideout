import { minigame } from '../store';

/** Rings on the game's own picture. This window lies exactly over the game, so places are parts of its size. */
export function Marks() {
  const m = minigame.value, marks = m.marks ?? [], [w, h] = m.size ?? [1, 1];
  const part = (n: number, of: number) => `${(100 * n) / Math.max(1, of)}%`;
  return (
    <div class="marks" aria-hidden="true">
      {marks.map((k, i) => (
        <div key={i} class={i ? 'ring also' : 'ring'} style={{ left: part(k.x, w), top: part(k.y, h), width: part(k.w, w), height: part(k.h, h), transform: k.turn ? `rotate(${k.turn}deg)` : undefined }} />
      ))}
      {marks[0] && <p style={{ left: part(marks[0].x + marks[0].w / 2, w), top: `min(${part(marks[0].y + marks[0].h, h)}, 100% - 3.2rem)` }}><span>Pick this one</span></p>}
    </div>
  );
}
