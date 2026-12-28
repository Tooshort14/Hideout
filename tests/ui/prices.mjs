// The Prices page, and what you type in yourself for what nobody has a price of.
import { COMPASS, FE, desk, done, goodNight, ok, samples, shots } from './desk.mjs';

const d = await desk({ env: { PRICES: `${samples}/api/prices.json` } });
await d.game(...goodNight(12));
const p = await d.open('#/prices');
const names = async () => (await p.locator('tbody th .name').allInnerTexts());
await p.getByRole('rowheader', { name: 'Inverse Image' }).waitFor();
const list = (await d.call('prices')).items;
ok(list.length > 150 && !list.some((i) => i.id === FE), `${list.length} prices, all of them in FE`);
ok((await names())[0] === 'Inverse Image' && (await names()).length === 40, 'what\u2019s worth the most comes first, the first 40');
await p.screenshot({ path: `${shots}/prices.png` });
await p.getByRole('button', { name: /^Show all \d+$/ }).click();
ok((await names()).length === list.length, 'and all of it with a click');

await p.getByRole('button', { name: 'Compasses' }).click();
const compasses = list.filter((i) => i.kind === 'compass').map((i) => i.name);
ok((await names()).every((n) => compasses.includes(n)), 'only compasses');
await p.getByRole('button', { name: 'Going up' }).click();
const change = async () => (await p.locator('tbody tr td:nth-child(4)').allInnerTexts());
const ups = await change();
ok(ups.length > 1 && ups.every((t) => /^Up \d+%$/.test(t)) && ups.map((t) => parseInt(t.slice(3), 10)).every((n, i, a) => !i || n <= a[i - 1]), `what goes up the most first: ${ups.slice(0, 4)}`);
await p.screenshot({ path: `${shots}/prices-up.png` });
await p.getByRole('button', { name: 'Going down' }).click();
ok((await change()).every((t) => /^Down \d+%$/.test(t)), 'and what goes down');
await p.getByRole('button', { name: 'Everything', exact: true }).click();
await p.getByRole('button', { name: 'Worth the most' }).click();
await p.getByRole('searchbox').fill('sandlord comp');
const row = p.getByRole('row').filter({ hasText: 'Sandlord Compass' });
await row.waitFor();
ok((await names()).length === 1 && (await row.locator('td').nth(3).innerText()) === '78', `it says how many you have: ${(await row.innerText()).replace(/\s+/g, ' ')}`);
await row.getByRole('button').click();
await p.getByRole('dialog', { name: 'Sandlord Compass' }).waitFor();
ok(true, 'a name opens how its price went');
await p.keyboard.press('Escape');
await p.getByRole('searchbox').fill('zzz');
await p.getByText('No price for \u201Czzz\u201D.').waitFor();
await p.getByRole('searchbox').fill('');

// A price somebody checks shows up while you look.
await d.game(['now'], ['search', COMPASS, [3, 3, 3]]);
await p.getByRole('searchbox').fill('sandlord comp');
await p.waitForFunction(() => /\b3\.0\b/.test(document.querySelector('tbody')?.innerText ?? ''), null, { timeout: 5000 });
ok(/you$/.test((await row.innerText()).trim()), 'a price check of yours is there right away');
await p.getByRole('searchbox').fill('');

// Your own prices
const loot = async () => (await d.call('farm')).session.loot;
const was = await loot();
await d.game(['now'], ['pick', [[1112, 3]]]);
await p.goto(`${d.url}/#/farm`);
await p.getByRole('button', { name: 'Type in what they\u2019re worth' }).click();
const box = p.getByRole('dialog', { name: 'Your own prices' });
const odd = (await d.call('prices')).missing.find((m) => m.id === 1112);
const field = box.getByLabel(`What one ${odd.name} is worth, in FE`);
await field.fill('abc');
ok(await box.locator('form').filter({ hasText: odd.name }).getByRole('button', { name: 'Save' }).isDisabled(), 'only a number can be saved');
await field.fill('0,5');
await p.keyboard.press('Enter');
await box.getByText(`${odd.name} counts for 0.5 FE now`).waitFor();
ok(Math.abs(await loot() - was - 1.3125) < 0.01, 'and it counts, after the tax');
await p.screenshot({ path: `${shots}/own-prices.png` });
await field.fill('1,500');
await box.locator('form').filter({ hasText: odd.name }).getByRole('button', { name: 'Save' }).click();
await box.getByText('counts for 1,500 FE now').waitFor();
await box.getByRole('button', { name: `Take back the price of ${odd.name}` }).click();
await box.getByText('Taken back.').waitFor();
ok(Math.abs(await loot() - was) < 0.01, 'taken back, it counts for nothing again');
ok(d.errors.length === 0, `no errors ${d.errors}`);
await d.close();
done();
process.exit();
