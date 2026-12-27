/**
 * How the pages talk to the engine. In the app that goes through Tauri; in a browser (for trying and testing) through
 * the test server. Both run the same engine.
 */
type Listener = (topic: string, value: unknown) => void;

interface Bridge {
  call<T>(cmd: string, args?: object): Promise<T>;
  /** Done once nothing that is told from here on can be missed. */
  listen(f: Listener): Promise<unknown>;
}

declare global {
  interface Window { __TAURI_INTERNALS__?: unknown }
}

export const inApp = window.__TAURI_INTERNALS__ !== undefined;

const app: Bridge = {
  async call(cmd, args = {}) {
    const { invoke } = await import('@tauri-apps/api/core');
    return invoke('call', { cmd, args });
  },
  async listen(f) {
    const { listen } = await import('@tauri-apps/api/event');
    return listen<{ topic: string; value: unknown }>('news', (e) => f(e.payload.topic, e.payload.value));
  },
};

const web: Bridge = {
  async call(cmd, args = {}) {
    const r = await fetch('/api/call', { method: 'POST', body: JSON.stringify({ cmd, args }) });
    const answer = await r.json();
    if (!r.ok) throw answer.error;
    return answer.value;
  },
  listen(f) {
    const events = new EventSource('/api/events');
    events.onmessage = (e) => { const { topic, value } = JSON.parse(e.data); f(topic, value); };
    return new Promise((ready) => { events.onopen = ready; });
  },
};

export const bridge: Bridge = inApp ? app : web;
export const call = bridge.call;

/** What went wrong, in words. The engine's errors are plain sentences already. */
export const words = (e: unknown): string => (typeof e === 'string' ? e : 'Something went wrong. Try again.');
