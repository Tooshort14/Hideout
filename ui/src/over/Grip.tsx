import type { RefObject } from 'preact';
import { fit, stays } from './fit';

/** The corner across from the one that stays put. Pulling it makes everything in the window bigger or smaller: live
    while you pull, and kept once you let go. */
export function Grip({ box, text, keep }: { box: RefObject<HTMLElement | null>; text: number; keep: (text: number) => void }) {
  const { right, bottom } = stays.value;
  const pull = (e: PointerEvent) => {
    if (e.button !== 0 || !box.current) return;
    const me = e.currentTarget as HTMLElement, { width: w, height: h } = box.current.getBoundingClientRect();
    const x = e.screenX, y = e.screenY;
    let now = text;
    const move = (m: PointerEvent) => {
      // How far away from the corner that stays, along the line between the two.
      const out = (right ? x - m.screenX : m.screenX - x) * w + (bottom ? y - m.screenY : m.screenY - y) * h;
      now = Math.min(3, Math.max(0.5, Math.round(text * (1 + out / (w * w + h * h)) * 100) / 100));
      document.documentElement.style.setProperty('--text', String(now));
      void fit();
    };
    const end = () => {
      me.removeEventListener('pointermove', move);
      me.removeEventListener('pointerup', end);
      me.removeEventListener('pointercancel', end);
      if (now !== text) keep(now);
    };
    me.setPointerCapture(e.pointerId);
    me.addEventListener('pointermove', move);
    me.addEventListener('pointerup', end);
    me.addEventListener('pointercancel', end);
  };
  return <button type="button" class={`grip ${right ? 'left' : 'right'} ${bottom ? 'top' : 'bottom'}`} title="Pull this corner to make it bigger or smaller" aria-label="Pull to make it bigger or smaller" onPointerDown={pull} />;
}
