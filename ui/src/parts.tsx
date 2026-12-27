import type { ComponentChildren, JSX } from 'preact';
import { useEffect, useRef, useState } from 'preact/hooks';
import { words } from './bridge';
import { trend } from './words';

/** A button that can fail: it waits while it works, and says it when something goes wrong. */
export function Do({ go, children, class: cls, ...rest }: { go: () => Promise<unknown> | void; children: ComponentChildren; class?: string } & Omit<JSX.IntrinsicElements['button'], 'onClick'>) {
  const [busy, setBusy] = useState(false);
  const [wrong, setWrong] = useState('');
  return (
    <>
      <button type="button" class={cls} disabled={busy} {...rest} onClick={async () => {
        setWrong('');
        const work = go();
        if (!work) return;
        setBusy(true);
        try { await work; } catch (e) { setWrong(words(e)); } finally { setBusy(false); }
      }}>{children}</button>
      {wrong && <span role="alert" class="cost bold">{wrong}</span>}
    </>
  );
}

/** Chalk marks: one for each line, bright for the ones done. */
export function Tally({ done, all, tall = 28 }: { done: number; all: number; tall?: number }) {
  const step = tall * 0.36, w = tall * 0.14;
  return (
    <svg class="tally" viewBox={`0 0 ${step * all + w} ${tall}`} style={{ width: `${(step * all + w) / 18}rem`, height: `${tall / 18}rem` }} aria-hidden="true">
      {Array.from({ length: all }, (_, i) => (
        <line key={i} x1={w + step * i + tall * 0.11} y1={w / 2 + 1} x2={w + step * i} y2={tall - w / 2 - 1} stroke={i < done ? 'var(--chalk)' : '#5A756F'} stroke-width={w} stroke-linecap="round" />
      ))}
    </svg>
  );
}

export function Tick({ state }: { state: 'done' | 'now' | 'later' }) {
  if (state === 'done') {
    return <svg class="tick" viewBox="0 0 46 46" fill="none" stroke="var(--gain)" stroke-width="6" stroke-linecap="round" stroke-linejoin="round" role="img" aria-label="Done"><path d="M7 25 L18 37 L40 9" /></svg>;
  }
  return <svg class="tick" viewBox="0 0 46 46" fill="none" stroke={state === 'now' ? 'var(--look)' : 'var(--edge)'} stroke-width="5" role="img" aria-label={state === 'now' ? 'Do this now' : 'Not done yet'}><circle cx="23" cy="23" r="18" /></svg>;
}

export function Trend({ change, tail = '' }: { change: number | null; tail?: string }) {
  const t = trend(change);
  return t ? <span class={t.up ? 'gain' : 'cost'} style={{ whiteSpace: 'nowrap' }}>{t.text}{tail}</span> : null;
}

/** A window on top of the page. Escape and clicking beside it close it. */
export function Dialog({ title, close, children }: { title: string; close: () => void; children: ComponentChildren }) {
  const ref = useRef<HTMLDialogElement>(null);
  // Marking text and letting go outside isn't a click outside: that also begins there.
  const outside = useRef(false);
  useEffect(() => { ref.current?.showModal(); }, []);
  return (
    <dialog ref={ref} onClose={close} onMouseDown={(e) => { outside.current = e.target === ref.current; }} onClick={(e) => { if (outside.current && e.target === ref.current) ref.current?.close(); }} aria-label={title}>
      <div>
        <div class="spread"><h2 style={{ fontSize: '1.5rem' }}>{title}</h2><button type="button" onClick={() => ref.current?.close()}>Close</button></div>
        {children}
      </div>
    </dialog>
  );
}

/** Asks once more before something that can't be undone. */
export function Sure({ children, ask, yes, go, small }: { children: ComponentChildren; ask: string; yes: string; go: () => Promise<unknown>; small?: boolean }) {
  const size = small ? 'small' : '';
  const [asking, setAsking] = useState(false);
  if (!asking) return <button type="button" class={size} onClick={() => setAsking(true)}>{children}</button>;
  // What it asks can be longer than what was there, and end up below what's in view.
  return <span class="row" ref={(el) => el?.scrollIntoView({ block: 'nearest' })}><span class="look bold">{ask}</span><Do class={`main ${size}`} go={async () => { await go(); setAsking(false); }}>{yes}</Do><button type="button" class={size} onClick={() => setAsking(false)}>Keep it</button></span>;
}
