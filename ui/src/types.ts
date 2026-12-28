export interface Status {
  state: 'no-game' | 'closed' | 'log-off' | 'starting' | 'sort-bag' | 'ok';
  folder: string | null;
  chosen: boolean;
  running: boolean;
  /** The game started with the whole screen to itself, so nothing may show over it. */
  fullscreen: boolean;
  talking: boolean | null;
  /** You logged in with Enable Log on, so it also hears what you wear and the prices you check. */
  whole: boolean;
  sorted: boolean;
  /** It worked at least once on this PC. */
  ready: boolean;
  prices: PriceState;
  version: string;
}
/** `at` with a `count` of 0: the price site was reached, and has nothing for this season yet. */
export interface PriceState { at: number | null; count: number; error: string | null }
export interface Best { name: string; n: number; worth: number; lucky: boolean }
export interface Run {
  id: number; name: string; tier: string; start: number; now: boolean; inside: boolean; time: number;
  /** What you did in the story that night. It isn't a map. */
  story: boolean;
  cost: number; loot: number; profit: number; best: Best | null; deaths: number; unpriced: number; costUnknown: boolean; unsure: number;
}
export interface Session {
  id: number; start: number; paused: boolean; idle: boolean; counting: boolean; elapsed: number; maps: number; avgMap: number | null;
  profit: number; loot: number; cost: number; perHour: number | null; perHourPlain: number | null;
  /** Inside maps, without town and the story. */
  perMinute: number | null;
  lucky: { name: string; n: number; worth: number }[];
  /** The night's loot, a kind of thing at a time, what's worth the most first. */
  drops: Shown[]; unsure: number; runs: Run[];
}
/** Something to put on a card. */
export interface Shown { id: number; name: string; kind: string; n: number; worth: number }
/** The real picture of a thing, and the colour of its card in the game. */
export interface Real { src: string; color: string }
export interface Low { name: string; kind: string; left: number; maps: number }
export interface Named { name: string; n: number }
export interface Farm { at: number; session: Session | null; last?: (Best & { at: number })[]; low?: Low[]; unpriced?: Named[]; costUnknown?: Named[] }
/** `typed`: your own guess, for what nobody has a price of. */
export type PriceFrom = 'fe' | 'own' | 'friend' | 'shared' | 'typed';
/** Better sold now, or worth keeping until about `day`. What's better sold fell from `day` on. `seasons`: how many earlier
 *  ones say so, 0 is this one so far. */
export interface Tip { sell: boolean; change: number; day: number; seasons: number }
export interface Priced extends Shown { each: number; week: number | null; from: PriceFrom; tip: Tip | null }
export interface Bag { at: number; total: number; sorted: boolean; known: boolean; items: Priced[]; up: Priced[]; sell: Priced[]; unpriced: Named[]; prices: PriceState; season: { day: number | null; earlier: boolean; next: number | null } }
export interface Found { id: number; name: string; each: number; sell: number; week: number | null; from: PriceFrom; who: string | null; players: number | null; tip: Tip | null }
/** Something with a price, and how many of it you have. */
export interface Listed extends Found { kind: string; have: number }
export interface Prices {
  items: Listed[];
  /** What you said it's worth. */
  yours: { id: number; name: string; kind: string; each: number }[];
  /** What dropped, was paid or is in your bag, and has no price. */
  missing: { id: number; name: string; kind: string; n: number }[];
}
/** All maps opened with the same things, taken together. Time, cost and FE are for one map, without the lucky drops. */
export interface Setup {
  name: string; tier: string; with: { id: number; name: string; n: number }[]; maps: number; time: number; cost: number;
  /** Nobody has a price for some of what it cost. */
  unknown: boolean;
  perMap: number; perMinute: number | null; lucky: number; luckyFe: number;
  /** So many maps that one good one doesn't decide. */
  enough: boolean;
  who: string[];
}
/** `all`: with your friends' maps, when you're in a group. */
export interface Maps { at: number; mine: Setup[]; all: Setup[] | null }
/** Day of the season and price. */
export interface Season { season: number; now: boolean; points: [number, number][]; best: [number, number] | null }
export interface History { id: number; name: string; today: number | null; tip: Tip | null; seasons: Season[] }
export interface Night {
  /** The season it was in, when that's over. */
  season: number | null;
  id: number; start: number; end: number; elapsed_ms: number; maps: number; profit: number; loot: number; cost: number;
  per_hour: number | null; per_hour_plain: number | null; per_minute: number | null;
}
export interface Settings {
  logFile: string | null; text: number; pictures: boolean;
  bar: { shown: boolean; big: boolean; locked: boolean; at: [number, number] | null; size: [number, number] | null; text: number; show: string[] };
  craft: { at: [number, number] | null; size: [number, number] | null; text: number; auto: boolean; screen: string | null };
  helpers: { on: boolean; skip: Game[]; rings: boolean; shelley: number; sea: 'memories' | 'sell'; at: [number, number] | null; size: [number, number] | null; text: number };
  keys: { bar: string; lock: string; craft: string; savePiece: string; look: string };
}
export type Slot = 'Weapon' | 'Off hand' | 'Helmet' | 'Chest' | 'Gloves' | 'Boots' | 'Belt' | 'Amulet' | 'Ring 1' | 'Ring 2';
export const SLOTS: Slot[] = ['Weapon', 'Off hand', 'Helmet', 'Chest', 'Gloves', 'Boots', 'Belt', 'Amulet', 'Ring 1', 'Ring 2'];
export interface GearLine { text: string; done: boolean; yours: string | null }
export interface PieceView {
  slot: Slot; name: string | null; kind: string | null; done: number; all: number; missing: string[]; lines: GearLine[];
  /** Its box was too long to see all of it, and the end hasn't been seen yet. */
  part: boolean;
  /** Yours next to it. For a ring that can be the one on your other hand. */
  picture: string | null; mine: { slot: Slot; name: string; lines: string[] } | null;
}
export interface BuildView {
  id: string; name: string; author: string; hero: string; level: number | null; skill: string; damage: number | null; link: string; gameCode: string;
  have: number; all: number; pieces: PieceView[]; empty: Slot[];
  /** How many pieces make it whole: 9 with a weapon for two hands. */
  whole: number;
}
export interface BuildListed { id: string; name: string; author: string; hero: string; skill: string; pieces: number; made: number }
/** `known`: the game's own list of lines is on this PC, so what you wear can fill itself in. */
export interface Builds { list: BuildListed[]; current: BuildView | null; saving: boolean; known: boolean; mine: { slot: Slot; name: string; kind: string; lines: string[] }[] }
export interface Craft {
  build: { id: string; name: string; author: string } | null; shown: boolean; saving?: boolean; slot?: Slot;
  slots?: { slot: Slot; there: boolean }[]; piece?: PieceView;
}
export interface FriendDay { day: string; fe: number; lucky: string | null; luckyFe: number | null }
export interface Friend { id: string; name: string; me: boolean; maker: boolean; hidden: boolean; cells: (FriendDay | null)[]; week: number | null }
interface FriendsAlways { online: boolean; gone: boolean; error: string | null; mine: number }
export interface Group extends FriendsAlways {
  group: string; invite: string; at: number; days: string[]; members: Friend[];
  lucky: { name: string; me: boolean; what: string; day: string; fe: number }[];
  playing: { name: string; map: string; perHour: number | null }[];
  builds: { id: string; name: string; hero: string; who: string; mine: boolean }[];
  /** The newest price checks of the group. */
  checks: { id: number; name: string; each: number; at: number; who: string; me: boolean }[];
}
export type Friends = Group | (FriendsAlways & { group: null });
export type Game = 'vorax' | 'tartarus' | 'voidSea' | 'arcana' | 'mistville';
export interface Mark { x: number; y: number; w: number; h: number; turn: number }
export interface Advice {
  headline: string; why: string; unit: string; choices: { label: string; value: string; best: boolean }[];
  doubt: string | null; ask: 'days' | 'die' | 'notes' | null;
}
export type Rarity = 'green' | 'blue' | 'purple' | 'gold' | 'red' | 'rainbow';
export const RARITIES: Rarity[] = ['green', 'blue', 'purple', 'gold', 'red', 'rainbow'];
export type Cell = { kind: 'empty' | 'trap' | 'heal' | 'event' } | { kind: 'chest'; rarity: Rarity } | { kind: 'notes'; n: number } | { kind: 'raise'; cap: Rarity; n: number };
/** `faces`: which faces a move note lets you choose, bit 0 for a one up to bit 5 for a six. */
export type Note = { kind: 'move'; back: boolean; faces: number } | { kind: 'raise'; cap: Rarity; n: number };
export interface Path {
  at: number; life: number; die: number; chests: Rarity[]; owed: number; over: boolean; hand: { note: Note; label: string }[];
  rows: { n: number; cell: Cell | null; here: boolean; to: boolean }[][]; advice: Advice; plays: object[];
}
export type Spot = 'open' | 'tower' | 'sanatorium' | 'ruins' | 'stele' | 'anxiety' | 'blindness';
export interface MistDay {
  day: number; sanity: number; most: number; cost: number | null; usual: number; start: number; advice: Advice;
  grid: { spot: Spot | 'start' | null; finish: number | null; maybe: boolean; pick: boolean }[];
}
export interface Minigame {
  shown: boolean; game?: Game | null; name?: string | null; busy?: boolean; advice?: Advice | null; marks?: Mark[]; size?: [number, number];
  trouble?: string | null; path?: Path | null; day?: MistDay | null;
}
