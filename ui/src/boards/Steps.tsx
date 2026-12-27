import { Do } from '../parts';

/** A number to click up and down. Windows over the game never take the keyboard, so there is nothing to type in. */
export function Steps({ name, value, low, high, by = 1, leap, set }: { name: string; value: number; low: number; high: number; by?: number; leap?: number; set: (n: number) => Promise<unknown> }) {
  const to = (n: number) => set(Math.min(high, Math.max(low, n)));
  return (
    <span class="steps-in" role="group" aria-label={name}>
      <span>{name}</span>
      {leap && <Do aria-label={`${name} ${leap} less`} disabled={value <= low} go={() => to(value - leap)}>{'\u2212'}{leap}</Do>}
      <Do aria-label={`${name} less`} disabled={value <= low} go={() => to(value - by)}>{'\u2212'}</Do>
      <b>{value}</b>
      <Do aria-label={`${name} more`} disabled={value >= high} go={() => to(value + by)}>+</Do>
      {leap && <Do aria-label={`${name} ${leap} more`} disabled={value >= high} go={() => to(value + leap)}>+{leap}</Do>}
    </span>
  );
}
