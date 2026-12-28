import { signal } from '@preact/signals';
import { bridge, call } from './bridge';
import type { Bag, Builds, Craft, Farm, Friends, Maps, Minigame, Night, Prices, Real, Settings, Status } from './types';

export const status = signal<Status | null>(null);
export const farm = signal<Farm | null>(null);
export const bag = signal<Bag | null>(null);
export const builds = signal<Builds | null>(null);
export const craft = signal<Craft | null>(null);
export const friends = signal<Friends | null>(null);
export const minigame = signal<Minigame>({ shown: false });
export const settings = signal<Settings | null>(null);
/** These three are looked up when their page opens. What was there the last time shows until then, so it's never empty. */
export const prices = signal<Prices | null>(null);
export const maps = signal<Maps | null>(null);
export const nights = signal<Night[] | null>(null);
export const lookUp = {
  prices: async () => { prices.value = await call<Prices>('prices'); },
  maps: async () => { maps.value = await call<Maps>('maps'); },
  nights: async () => { nights.value = await call<Night[]>('nights'); },
};
/** The real pictures there are, by the thing's number. */
export const things = signal<Record<string, Real>>({});
export const real = (id: number): Real | undefined => (settings.value?.pictures === false ? undefined : things.value[id]);
/** The windows over the game only show FE. */
const pictures = async () => { things.value = await call('things', location.hash.startsWith('#/over/') ? { id: 100300 } : {}); };

/** In the background, and only where there are pages: the windows over the game show none of it. */
const refresh = (...what: (keyof typeof lookUp)[]) => { if (!location.hash.startsWith('#/over/')) for (const w of what) void lookUp[w]().catch(() => undefined); };
/** Goes up when a night was filed away, so lists know to look again. */
export const nightsChanged = signal(0);
/** The last short message over the game. */
export const said = signal<{ text: string; good: boolean } | null>(null);
/** A newer Hideout, ready to install. */
export const update = signal<{ version: string; notes: string | null } | null>(null);
/** This copy can update itself. */
export const updates = signal(false);
/** The new version you don't want to hear about right now. */
export const later = signal('');
/** Hotkeys that another program already has. */
export const keyTrouble = signal<string[]>([]);
/** The clock, for everything that ticks. */
export const now = signal(Date.now());

const topics: Record<string, (v: unknown) => void> = {
  status: (v) => { status.value = v as Status; },
  farm: (v) => {
    const maps = (f: Farm | null) => f?.session?.maps;
    const more = maps(farm.value) !== maps(v as Farm);
    farm.value = v as Farm;
    now.value = Date.now();
    if (more) refresh('maps');
  },
  bag: (v) => { bag.value = v as Bag; },
  builds: (v) => { builds.value = v as Builds; },
  craft: (v) => { craft.value = v as Craft; },
  friends: (v) => { friends.value = v as Friends; },
  minigame: (v) => { minigame.value = v as Minigame; },
  settings: (v) => { settings.value = v as Settings; },
  nights: () => { nightsChanged.value++; refresh('nights', 'maps'); },
  things: () => { void pictures().catch(() => undefined); },
  say: (v) => { said.value = v as { text: string; good: boolean }; },
  update: (v) => { update.value = v as typeof update.value; },
  keys: (v) => { keyTrouble.value = v as string[]; },
};

export async function start(): Promise<void> {
  // Listening comes first, so nothing falls between what is asked for here and what is told next.
  await bridge.listen((topic, value) => topics[topic]?.(value));
  await Promise.all([pictures().catch(() => undefined), ...['settings', 'status', 'farm', 'bag', 'builds', 'craft', 'friends', 'minigame'].map(async (t) => topics[t](await call(t)))]);
  refresh('prices', 'maps', 'nights');
  void call('said').then((v) => { if (v) topics.say(v); });
  // Only the app knows about new versions, not the test server.
  void call<{ can: boolean; next: { version: string; notes: string | null } | null }>('update').then((u) => { updates.value = u.can; update.value = u.next; }, () => undefined);
  setInterval(() => { now.value = Date.now(); }, 1000);
}

/** Does something and takes the answer as the new state of that topic. */
export async function act(cmd: string, args: object = {}, topic?: string): Promise<void> {
  const value = await call(cmd, args);
  if (topic) topics[topic](value);
}

/** Looks for a newer Hideout right now. */
export async function lookForUpdate(): Promise<void> {
  later.value = '';
  update.value = await call('update.look');
}

export const change = (patch: object): Promise<void> => act('settings.set', patch, 'settings');
