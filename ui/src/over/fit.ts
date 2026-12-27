import { signal } from '@preact/signals';
import { useEffect, useLayoutEffect, useRef } from 'preact/hooks';
import { call, inApp } from '../bridge';

/** Which of the windows over the game this is. */
const me = location.hash.split('/')[2];

/** Which of the window's edges stay where they are when its size changes. The app knows: it depends on the corner it's in. */
export const stays = signal({ right: false, bottom: true });

let box: HTMLElement | null = null;
let last = '', busy = false, again = false;

/** Makes the window exactly as big as what's in it. The app gives it the place that goes with that size. `anyway`: also
    when it is that big already. */
export async function fit(anyway = false): Promise<void> {
  if (!inApp) return;
  if (busy) { again = true; return; }
  const r = box?.getBoundingClientRect(), w = Math.ceil(r?.width ?? 0), h = Math.ceil(r?.height ?? 0);
  // Nothing in it yet.
  if (!w || !h || (last === `${w} ${h}` && !anyway)) return;
  last = `${w} ${h}`;
  busy = true;
  try {
    const s = await call<typeof stays.value | null>('fit', { window: me, width: w, height: h });
    if (s && (s.right !== stays.value.right || s.bottom !== stays.value.bottom)) stays.value = s;
  } finally {
    busy = false;
  }
  // It changed in the meantime.
  if (again) { again = false; await fit(); }
}

/** Keeps the window fitting what's in it. */
export function useFit<T extends HTMLElement>() {
  const ref = useRef<T>(null);
  // While a window is hidden nobody watches its size. Measured after every change, it's right when it shows.
  useLayoutEffect(() => {
    box = ref.current;
    void fit();
  });
  useEffect(() => {
    if (!inApp || !ref.current) return;
    const now = () => void fit(), watch = new ResizeObserver(now);
    watch.observe(ref.current);
    document.fonts.addEventListener('loadingdone', now);
    return () => {
      watch.disconnect();
      document.fonts.removeEventListener('loadingdone', now);
    };
  }, []);
  return ref;
}

/** No window over the game gets taller than the screen has room for: what doesn't fit scrolls. */
export const fits = inApp ? { maxHeight: `${Math.round(screen.availHeight * 0.86)}px`, overflowY: 'auto' as const } : {};

/** Lets you drag the window by anything that isn't a button. */
export async function drag(e: MouseEvent): Promise<void> {
  if (!inApp || e.button !== 0 || (e.target as HTMLElement).closest('button, input, a, label, select, textarea')) return;
  await call('drag', { window: me });
}
