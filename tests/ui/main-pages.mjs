import { ABYSS, BEACON, FE, desk, done, goodNight, ok, samples, shots } from './desk.mjs';
const d = await desk({ env: { PRICES: `${samples}/api/prices.json` } });
const shot = (page, name, o = {}) => page.screenshot({ path: `${shots}/${name}.png`, ...o });

// Nothing yet
let p = await d.open('#/farm');
ok(await p.getByRole('heading', { name: 'No maps yet' }).isVisible(), 'an empty Farming page says what to do');
const mini = p.getByRole('group', { name: 'Mini window' });
const pick = async (name) => { await mini.getByRole('button', { name, exact: true }).click(); await p.waitForTimeout(150); return (await d.call('settings')).bar; };
ok(await mini.getByRole('button', { name: 'Small', pressed: true }).isVisible(), 'it has the mini window, on and small to begin with');
ok(await p.getByText('It counts along in the bottom left').isVisible(), 'and says where that is');
await shot(p, 'farm-empty');
ok((await pick('Big')).big, 'it can be big');
ok(!(await pick('Off')).shown, 'or off');
{ const b = await pick('Small'); ok(b.shown && !b.big, 'or small again'); }
await d.call('settings.set', { bar: { at: [500, 300], size: [490, 82] } });
await p.getByText('It counts along where you put it').waitFor();
await p.getByRole('button', { name: 'Put it back in the bottom left' }).click();
await p.getByText('It counts along in the bottom left').waitFor();
ok((await d.call('settings')).bar.at === null, 'a mini window you dragged away can go back to its corner');
{
  const none = await d.open('#/over/bar', { width: 500, height: 80 });
  const now = await none.evaluate(() => { const h = new Date().getHours(); return h >= 17 || h < 6 ? 'tonight 0' : 'today 0'; });
  ok((await none.locator('.strip').innerText()).replace(/\s+/g, ' ') === now, `before the first map it says ${now}`);
  ok(await none.locator('.strip').evaluate((e) => getComputedStyle(e).userSelect) === 'none', 'dragging it doesn\u2019t mark its words');
  await none.close();
}
const shows = (name) => p.getByRole('group', { name: 'What the small one shows' }).getByLabel(name, { exact: true });
ok(await shows('Tonight').isChecked() && !await shows('Last drop').isChecked(), 'you pick what the small one shows');
await p.goto(`${d.url}/#/setup`);
ok(await p.getByRole('heading', { name: 'Three steps' }).isVisible(), 'setup starts with three steps');
ok(await p.getByRole('img', { name: 'Done', exact: true }).count() === 1, 'finding the game ticks itself');
ok(await p.getByText('Press Return to login screen').isVisible(), 'and it says where to click in the game');
await shot(p, 'setup-first', { fullPage: true });

// Logging off
await d.game(['new', 60000], ['log', false], ['now']);
await p.goto(`${d.url}/#/farm`);
ok(await p.getByText('Enable Log is off in the game').isVisible(), 'log off is said on the Farming page');
ok(await p.getByText('Enable Log is off. Nothing is being counted.').isVisible(), 'and on the side');
await shot(p, 'farm-log-off');

// The first evening of a season: an empty bag and no maps yet, but the story counts
const walk = Array.from({ length: 9 }, (_, i) => [['story', `11000${i + 1}`, `s${i}`], ['wait', 5 * 60000], ['pick', [[5011, 1]]], ['wait', 3 * 60000]]).flat();
await d.game(['new', 80 * 60000], ['log', true], ['login', 'Riley'], ['bag'], ['town'], ...walk, ['pick', [[FE, 13]]], ['die'], ['wait', 2 * 60000], ['now'], ['pick', [[FE, 1]]]);
await p.getByRole('rowheader', { name: 'The story, now' }).waitFor();
const tale = (await d.call('farm')).session;
ok(tale.maps === 0 && tale.runs.length === 1 && tale.loot > 14, 'the story is a line of its own, and counts');
ok(await p.locator('.note').count() === 0, 'an empty bag needs no sorting');
await shot(p, 'farm-story');
{
  const over = await d.open('#/over/bar', { width: 700, height: 120 });
  ok(/story/.test(await over.locator('.strip').innerText()), 'the mini window says it\u2019s the story');
  await over.close();
}
await d.call('farm.end');
await d.call('night.delete', { id: (await d.call('nights'))[0].id });

// A whole night
await d.game(...goodNight(31));
await p.waitForTimeout(600);
const farm = await d.call('farm');
console.log('    profit', farm.session.profit.toFixed(1), 'per hour', farm.session.perHour?.toFixed(1), 'plain', farm.session.perHourPlain?.toFixed(1), 'maps', farm.session.maps, 'low', JSON.stringify(farm.low));
ok(farm.session.maps === 31, '31 maps counted');
ok(farm.session.lucky.length === 1 && farm.session.lucky[0].name === 'Mist Essence', 'one lucky drop');
ok((await p.locator('.big').innerText()).startsWith('+'), 'the big number shows');
ok(await mini.isVisible(), 'the mini window is there too');
const cards = p.getByRole('list', { name: 'What dropped' }).getByRole('listitem');
ok(await cards.count() === Math.min(8, farm.session.drops.length), `what dropped is on cards: ${await cards.count()}`);
ok(await cards.first().evaluate((e) => e.innerText.replace(/\s+/g, ' ').trim()) === `${farm.session.drops[0].n} ${farm.session.drops[0].name} ${farm.session.drops[0].worth.toFixed(farm.session.drops[0].worth >= 99.95 ? 0 : 1)} FE`, `with how many and what they're worth: ${(await cards.first().innerText()).replace(/\s+/g, ' ')}`);
ok(await cards.first().locator('svg').count() >= 1, 'and a picture');
await shot(p, 'farm');
const before = await p.locator('tbody tr').first().locator('td').first().innerText();
await p.waitForTimeout(2200);
ok(before !== await p.locator('tbody tr').first().locator('td').first().innerText(), 'the map timer runs');
await p.getByRole('button', { name: 'Show all 31 maps' }).click();
ok(await p.locator('tbody tr').count() === 31, 'show all maps');
await p.locator('tbody tr').nth(2).hover();
await p.getByRole('button', { name: /Don.t count Glacial/ }).nth(2).click();
await p.waitForTimeout(300);
ok(await p.locator('tbody tr').count() === 30, 'a map can be left out');
await p.getByRole('button', { name: 'Show the last 6' }).click();
ok(await p.locator('tbody tr').count() === 6, 'back to six');

// Live pickup
const was = (await d.call('farm')).session.loot;
await d.game(['now'], ['pick', [[FE, 25]]]);
ok(Math.abs((await d.call('farm')).session.loot - was - 25) < 0.01, 'a live pickup counts');
await p.waitForTimeout(500);

// Pause
await p.getByRole('button', { name: 'Pause' }).click();
await p.getByRole('button', { name: 'Carry on' }).waitFor();
await d.game(['now'], ['pick', [[FE, 500]]]);
ok(Math.abs((await d.call('farm')).session.loot - was - 25) < 0.01, 'paused loot is not counted');
await p.getByRole('button', { name: 'Carry on' }).click();
await p.getByRole('button', { name: 'Pause' }).waitFor();

// Bag
await p.goto(`${d.url}/#/bag`);
await p.getByRole('heading', { name: 'Your bag' }).waitFor();
ok(await p.getByRole('list', { name: 'In your bag' }).getByRole('listitem').count() >= 5, 'the bag shows what you have');
await shot(p, 'bag');
await p.getByRole('searchbox').fill('mist ess');
await p.getByRole('rowheader', { name: 'Mist Essence' }).waitFor();
await shot(p, 'bag-price-check');
await p.getByRole('searchbox').fill('zzz nothing');
await p.getByText('No price for').waitFor();
await p.getByRole('searchbox').fill('');

// Setup done
await p.goto(`${d.url}/#/setup`);
ok(await p.getByRole('heading', { name: 'You\u2019re set' }).isVisible(), 'setup is all ticked');
await shot(p, 'setup-done', { fullPage: true });
await p.getByRole('button', { name: 'It\u2019s stuck, help me' }).click();
await p.getByRole('dialog').waitFor();
await shot(p, 'setup-stuck');
await p.keyboard.press('Escape');
ok(await p.getByRole('dialog').count() === 0, 'Escape closes the help');
await p.getByRole('button', { name: /Bigger text in this window/ }).click();
await p.waitForTimeout(200);
ok(await p.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue('--text')) === '1.1', 'text grows');
await p.getByRole('button', { name: /Smaller text in this window/ }).click();
await p.getByRole('button', { name: /Change the keys for: Crafting window/ }).click();
await p.keyboard.press('Control+Alt+B');
ok(await p.getByText('already used for').isVisible(), 'keys already used are refused');
await p.keyboard.press('Control+Alt+K');
await p.waitForTimeout(200);
ok((await d.call('settings')).keys.craft === 'Ctrl+Alt+K', 'new keys are kept');
ok(await mini.isVisible() && await p.getByText('Can\u2019t see it in the game? Pick windowed fullscreen').isVisible(), 'setup has the mini window, and what to do when it doesn\u2019t show');
for (const [from, button, to] of [[1.04, 'Bigger', 1.1], [1.04, 'Smaller', 1], [0.55, 'Smaller', 0.5], [1, 'Bigger', 1.1]]) {
  await d.call('settings.set', { bar: { text: from } });
  await p.getByText(`${Math.round(from * 100)}%`).first().waitFor();
  await p.getByRole('button', { name: `${button} text of the mini window` }).click();
  await p.waitForTimeout(150);
  ok((await d.call('settings')).bar.text === to, `${button.toLowerCase()} than ${Math.round(from * 100)}% is ${Math.round(to * 100)}%`);
}
await d.call('settings.set', { bar: { text: 1 } });
await d.game(['mode', 0]);
ok(await p.getByText('The game started in fullscreen').isVisible(), 'and that it started in fullscreen');
await shot(p, 'setup-fullscreen', { fullPage: true });
ok(await p.getByText('the screen the game calls').count() === 0, 'nothing about the crafter until one with another name is learned');
await d.call('settings.set', { craft: { screen: 'NewSmithy' } });
await p.getByText('It also opens with the screen the game calls NewSmithy').waitFor();
await p.getByRole('button', { name: 'Leave it out' }).click();
await p.waitForTimeout(300);
ok((await d.call('settings')).craft.screen === null && await p.getByText('the screen the game calls').count() === 0, 'a screen learned wrong can be left out');
await p.getByRole('link', { name: 'Who made the parts' }).click();
await p.getByRole('heading', { name: 'Who made the parts' }).waitFor();
await shot(p, 'credits');

// Over the game
const bar = await d.open('#/over/bar', { width: 760, height: 120 });
await bar.evaluate(() => { document.body.style.background = '#6B5341'; });
const strip = () => bar.locator('.strip').innerText().then((t) => t.replace(/\s+/g, ' '));
ok(/^(today|tonight) \+\d+ an hour \d+ map \+25\.0 \d+:\d\d$/.test(await strip()), `the small one is a few numbers: ${await strip()}`);
ok((await bar.locator('.strip').boundingBox()).height < 40, 'and thin');
await shot(bar, 'bar-small');
await d.call('settings.set', { bar: { show: ['tonight', 'drop'] } });
await bar.getByText('Flame Elementium').waitFor();
ok(/^(today|tonight) \+\d+ Flame Elementium 25\.0$/.test(await strip()), `it shows what you pick: ${await strip()}`);
await d.call('settings.set', { bar: { show: [] } });
await bar.waitForTimeout(200);
ok(/^(today|tonight) \+\d+$/.test(await strip()), 'and never nothing');
await d.call('settings.set', { bar: { show: ['tonight', 'hour', 'map', 'time'] } });
await bar.locator('.strip').dblclick();
await bar.setViewportSize({ width: 460, height: 760 });
await bar.locator('.panel').waitFor();
await shot(bar, 'bar-big');
ok(await bar.getByText(/^Maps, about \d+ minutes? each$/).isVisible(), 'the big one has the maps too');
ok((await bar.locator('.panel').boundingBox()).height < 500, `and isn\u2019t half your screen: ${Math.round((await bar.locator('.panel').boundingBox()).height)}`);
await bar.getByRole('button', { name: 'Small', exact: true }).click();
await bar.locator('.strip').waitFor();
await bar.locator('.strip').dblclick();
await bar.locator('.panel').waitFor();
await bar.getByRole('button', { name: 'Lock' }).click();
await bar.getByText('unlocks it').waitFor();
ok((await d.call('settings')).bar.locked, 'the big one locks');
ok(await bar.locator('.grip').count() === 0, 'and has no corner to pull then');
await d.call('settings.set', { bar: { locked: false, big: false } });

// A page is never empty, not even for the moment it takes to look something up.
await p.goto(`${d.url}/#/setup`);
await p.waitForTimeout(500);
for (const name of ['Maps', 'Prices']) {
  const words = await p.evaluate(async (name) => {
    [...document.querySelectorAll('.menu a')].find((a) => a.textContent === name).click();
    await new Promise((r) => addEventListener('hashchange', r, { once: true }));
    await new Promise(requestAnimationFrame);
    return document.querySelector('main').innerText.length;
  }, name);
  ok(words > 100, `${name} is there at once: ${words} letters`);
}

// End the night, start another, compare
await p.goto(`${d.url}/#/farm`);
await p.getByRole('button', { name: 'End session' }).click();
await p.getByRole('heading', { name: 'No maps yet' }).waitFor();
// It's looked up once the night is filed away, so it comes a moment after the heading.
ok(await p.getByText('Last time, in 30 maps').waitFor({ timeout: 5000 }).then(() => true, () => false), 'the last night is mentioned');
await shot(p, 'farm-after');
await d.game(['now'], ['town'], ['pay', [[BEACON, 1]]], ['map', ABYSS, 'x1'], ['pick', [[FE, 6]]]);
await p.goto(`${d.url}/#/nights`);
await p.getByRole('button', { name: 'Compare' }).first().click();
await p.getByRole('rowheader', { name: 'FE a map' }).waitFor();
await shot(p, 'nights');
await p.getByRole('button', { name: 'Delete this night' }).click();
await p.getByRole('button', { name: 'Keep it' }).click();
await p.getByRole('button', { name: 'Delete this night' }).click();
await p.getByRole('button', { name: 'Delete', exact: true }).click();
await p.getByText('No finished nights yet').waitFor();
ok((await d.call('nights')).length === 0, 'a night can be deleted');

// A new version, and who made the parts.
await d.game(['news', 'update', { version: '0.2.0', notes: 'The new season\u2019s minigame is in.' }]);
await p.getByText('Hideout 0.2.0 is ready.').waitFor();
await shot(p, 'new-version');
await p.getByRole('button', { name: 'Update now' }).click();
await p.locator('.note [role=alert]').waitFor();
ok(true, 'an update that fails says so');
await p.getByRole('button', { name: 'Later' }).click();
ok(await p.getByText('Hideout 0.2.0 is ready.').count() === 0, 'later puts it away');
// You don't have to wait until it looks by itself. The test server has no new versions, so the app's answers are made up.
await p.goto(`${d.url}/#/setup`);
await p.getByText('Version ').waitFor();
ok(await p.getByRole('button', { name: 'Look for a new version' }).count() === 0, 'a copy that doesn\u2019t update itself has no button for it');
let waits = null;
await p.route('**/api/call', async (r) => {
  const { cmd } = r.request().postDataJSON();
  if (!cmd.startsWith('update')) return r.fallback();
  await r.fulfill({ json: { value: cmd === 'update' ? { can: true, next: null } : waits } });
});
await p.reload();
await p.getByRole('button', { name: 'Look for a new version' }).click();
await p.getByText('You have the newest one').waitFor();
ok(true, 'it says when there is none');
await shot(p, 'setup-newest', { fullPage: true });
waits = { version: '0.2.0', notes: 'The new season\u2019s minigame is in.' };
// The answer goes away with the page, so the other page has to be there first.
await p.goto(`${d.url}/#/farm`);
await p.getByText('You have the newest one').waitFor({ state: 'detached' });
await p.goto(`${d.url}/#/setup`);
await p.getByRole('button', { name: 'Look for a new version' }).click();
await p.getByText('Hideout 0.2.0 is ready.').waitFor();
await p.getByRole('button', { name: 'Later' }).click();
await p.getByRole('button', { name: 'Look for a new version' }).click();
ok(await p.getByText('Hideout 0.2.0 is ready.').waitFor().then(() => true), 'asking again brings it back');
await p.unroute('**/api/call');
await p.goto(`${d.url}/#/credits`);
await p.getByRole('button', { name: 'Show all the licences' }).click();
await p.locator('.licences').waitFor();
ok((await p.locator('.licences').innerText()).includes('GNU GENERAL PUBLIC LICENSE') && (await p.locator('.licences').innerText()).includes('lauhinsnsd-dotcom'), 'every licence is in the app');
await shot(p, 'credits');

ok(d.errors.length === 0, `no errors on the pages ${d.errors.join(' | ')}`);
await d.close();

// No internet on the first night
const e = await desk({ env: { PRICES: '' } });
p = await e.open('#/farm');
await e.game(...goodNight(4));
await p.getByText('No prices yet, so only Flame Elementium counts').waitFor();
ok(await p.locator('tbody tr').first().locator('.cost').first().innerText().then((t) => t.startsWith('?')), 'a cost nobody has a price for is a question mark, not 0.0');
await shot(p, 'farm-no-prices');
await e.game(['prices', (await import('node:fs')).readFileSync(`${samples}/api/prices.json`, 'utf8')]);
await e.call('prices.refresh');
await p.getByText('No prices yet').waitFor({ state: 'detached' });
await e.game(['town'], ['give', 103, 777125, 5], ['sort'], ['pay', [[777125, 1], [BEACON, 1]]], ['map', ABYSS, 'u1'], ['pick', [[FE, 3]]]);
await p.getByText('The profit is too high').waitFor();
ok(/\+ \?/.test(await p.locator('tbody tr').first().locator('.cost').first().innerText()), 'a cost that is partly known says so');
await shot(p, 'farm-cost-unknown');
ok(e.errors.length === 0, `no errors without prices ${e.errors.join(' | ')}`);
await e.close();
done();
