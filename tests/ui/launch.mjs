// The evening season 15 opens, from the last maps of season 14 to the third day, the way it looks on a friend's screen.
import { FE, OPENS, desk, done, goodNight, ok, samples, shots } from './desk.mjs';

const PRICES = `${samples}/api/prices.json`;
const MIN = 60000, HOUR = 60 * MIN, DAY = 24 * HOUR;
const RESONANCE = 5028, COMPASS = 10250, NIGHTMARE = 10200, FIRST = 400000;
const list = (...rows) => JSON.stringify({ currency: 'FE', items: rows.map(([id, name, price]) => ({ id, name, price, players7d: 4, change24h: null, change7d: null })) });

const d = await desk({ now: OPENS - 10 * MIN, zone: 'America/Los_Angeles', env: { PRICES } });
await d.game(...goodNight());
const farm = await d.open('#/farm'), bag = await d.open('#/bag'), mini = await d.open('#/over/bar', { width: 700, height: 120 });
const big = () => farm.locator('.big').first().innerText().then((t) => t.replace(/\s+/g, ' '));
const refresh = async () => { try { await d.call('prices.refresh'); } catch { /* the page says it */ } await farm.waitForTimeout(700); };

// Ten to six.
await farm.getByRole('heading', { name: 'Today' }).waitFor();
const before = await big();
ok(/^\+\d/.test(before), `the last night of season 14: ${before}`);
await bag.getByText('Tips to sell or keep start with the new season on January 14.').waitFor();
ok(true, 'the bag says when the tips start');
await bag.screenshot({ path: `${shots}/launch-1-before.png` });

// Six o'clock. The game is closed for its update.
await d.game(['quit']);
await d.at(OPENS + MIN);
await farm.getByRole('heading', { name: 'No maps yet' }).waitFor();
ok((await farm.locator('.lines').first().innerText()).includes(before), 'the night is over, and what you made is kept');
await bag.getByText('Hideout hasn’t seen your bag yet.').waitFor();
ok(true, 'the old bag is gone');
await refresh();
await farm.screenshot({ path: `${shots}/launch-2-opened.png` });

// In the new season with a new character.
await d.at(OPENS + 12 * MIN);
await d.game(['restart'], ['log', true], ['season'], ['login', 'Riley'], ['bag'], ['town']);
await bag.getByText('Your bag is empty.').waitFor();
ok(await bag.getByText('hasn’t seen your bag').count() === 0 && await bag.getByText('press Price Check').count() === 0, 'an empty bag is known, and there’s nothing in it to look up');
await bag.screenshot({ path: `${shots}/launch-3-new-bag.png` });
await d.game(['clock', OPENS + 15 * MIN], ['story', '110001', 'a'], ['wait', 3 * MIN], ['pick', [[FE, 2]]], ['wait', 40 * MIN], ['pick', [[FE, 5], [RESONANCE, 3]]], ['town']);
await d.at(OPENS + HOUR);
await farm.getByText('The season just started and nobody has prices yet').waitFor();
ok(await big() === '+7.0 FE', `Flame Elementium counts: ${await big()}`);
ok(await farm.getByText('on their way').count() === 0, 'and it doesn’t promise what isn’t there');
await farm.screenshot({ path: `${shots}/launch-4-story.png` });
await bag.getByText('The season just started and nobody has prices yet').waitFor();
ok(await bag.getByText('press Price Check').count() === 1, 'the bag says it too, and only once how to get some');
await bag.screenshot({ path: `${shots}/launch-5-bag.png` });

// The first maps, with beacons from town.
await d.at(OPENS + 5 * HOUR);
await d.game(['town'], ['other', 'BuyVendorGoods', [[FIRST, 6]]], ['pay', [[FIRST, 1]]], ['map', '1011000', 'a'], ['wait', 4 * MIN], ['pick', [[FE, 6], [RESONANCE, 4], [NIGHTMARE, 2]]], ['town'], ['wait', MIN], ['pay', [[FIRST, 1]]], ['map', '1011000', 'b'], ['wait', 3 * MIN], ['pick', [[FE, 9], [COMPASS, 1]]]);
await d.at(OPENS + 5 * HOUR + 9 * MIN);
const row = farm.getByRole('row').nth(1);
ok(/\?/.test(await row.innerText()), 'nobody knows yet what the beacon was worth');
// You look up what you have the most of.
await d.game(['search', RESONANCE, [6, 6, 6.5]]);
ok(/6\.0/.test(await row.locator('td').nth(1).innerText()), `now the beacon has a price too: ${await row.locator('td').nth(1).innerText()}`);
await bag.getByRole('button', { name: 'List', exact: true }).click();
ok(await bag.getByRole('row').filter({ hasText: 'Netherrealm resonance' }).count() === 1, 'and what you looked up is worth something in the bag');
await farm.screenshot({ path: `${shots}/launch-6-maps.png` });
await bag.screenshot({ path: `${shots}/launch-7-price-check.png` });
await mini.screenshot({ path: `${shots}/launch-8-mini.png` });

// The price site moves on.
await d.game(['site', 15], ['prices', list()]);
await refresh();
await farm.getByText('The season just started and nobody has prices yet').waitFor();
await d.game(['prices', list([RESONANCE, 'Netherrealm resonance', 5.5], [NIGHTMARE, 'Nightmare Compass', 14])]);
await refresh();
await farm.getByText('Not in the total, because nobody has a price for it').waitFor();
ok(await farm.getByText('nobody has prices yet').count() === 0, 'the first prices of the season are in');
await farm.screenshot({ path: `${shots}/launch-9-first-prices.png` });

// The third day.
await d.at(OPENS + 2 * DAY + 3 * HOUR);
await refresh();
await bag.getByText('Day 3 of the season.').waitFor();
const tip = async (name) => (await bag.getByRole('row').filter({ has: bag.getByRole('rowheader', { name }) }).locator('td').last().innerText()).trim();
ok(await tip('Nightmare Compass') === 'Sell by day 9', `nobody wrote down how prices went before day 7, and it was worth the most on day 9: ${await tip('Nightmare Compass')}`);
ok(await bag.getByRole('heading', { name: 'Sell these first' }).count() === 0, 'and there’s no hurry yet');
await bag.screenshot({ path: `${shots}/launch-10-day-3.png` });
await bag.getByRole('rowheader', { name: 'Nightmare Compass' }).getByRole('button').click();
await bag.getByRole('dialog', { name: 'Nightmare Compass' }).getByText(/^Sell by day 9\. Last season it lost 35% in the two weeks after day 9\./).waitFor();
await bag.waitForTimeout(300);
await bag.screenshot({ path: `${shots}/launch-11-chart.png` });
await bag.keyboard.press('Escape');
const nights = await d.open('#/nights');
await nights.getByRole('rowheader', { name: 'Season 14' }).waitFor();
ok(await nights.locator('tbody tr').count() === 4 && (await nights.locator('tbody tr').nth(2).innerText()).trim() === 'Season 14', 'last season’s nights are under their own name');
await nights.screenshot({ path: `${shots}/launch-12-nights.png` });
const maps = await d.call('maps');
ok(maps.mine.length === 1 && maps.mine[0].tier === '2' && maps.mine[0].maps === 2, `and which maps pay best starts over: ${JSON.stringify(maps.mine.map((m) => [m.name, m.tier, m.maps]))}`);
ok(d.errors.length === 0, `no errors on any page ${d.errors.join(' | ')}`);
await d.close();
done();
