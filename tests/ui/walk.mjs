// A walk through every page: clicks what people click, and looks whether it does what it should. The quick check
// (quick.mjs) does it in a browser, tests/windows/try.mjs in the real app on Windows. It needs a good night to look at
// (`goodNight()` in desk.mjs) and nothing from `samples`.
//
// When you change something people see or click, add it to that page here, with a picture.

/** `shot(name)` takes a picture, `game(...steps)` makes something happen in the pretend game. */
export async function walk(p, { ok, shot, game }) {
  const to = (name) => p.getByRole('navigation', { name: 'Main' }).getByRole('link', { name, exact: true }).click();
  const button = (name) => p.getByRole('button', { name, exact: true });
  const h1 = (name) => p.getByRole('heading', { level: 1, name }).waitFor();
  /** A page goes wrong on its own: what comes after it still gets its turn. */
  const page = async (name, look) => {
    try {
      await look();
      const words = await p.locator('main').innerText();
      ok(!/undefined|NaN|\[object|Something went wrong/.test(words), `${name}: no broken words`);
      ok(await p.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth), `${name}: nothing sticks out`);
      ok(true, `${name}: everything there answers`);
    } catch (e) {
      ok(false, `${name}: ${String(e.message ?? e).split('\n').slice(0, 4).join(' ')}`);
      await p.keyboard.press('Escape').catch(() => {});
    }
    await shot(name);
  };

  await page('farming', async () => {
    await to('Farming');
    await button('End session').waitFor();
    ok((await p.locator('.big').innerText()).startsWith('+'), 'farming: the night made something');
    ok(await p.getByRole('list', { name: 'What dropped' }).getByRole('listitem').count() > 0, 'farming: what dropped is on cards');
    await button('Show all 31 maps').click();
    ok(await p.locator('tbody tr').count() === 31, 'farming: all 31 maps are there');
    await button('Show the last 6').click();
    ok(await p.locator('tbody tr').count() === 6, 'farming: and the last six');
    await button('Pause').click();
    await button('Carry on').click();
    await button('Pause').waitFor();
  });
  await page('farming-picked-up', async () => {
    const big = p.locator('.big'), was = await big.innerText();
    await game(['now'], ['pick', [[100300, 5000]]]);
    await p.waitForFunction((was) => document.querySelector('.big')?.innerText !== was, was, { timeout: 15000 });
    ok(parseFloat((await big.innerText()).replace(/[^\d.]/g, '')) > parseFloat(was.replace(/[^\d.]/g, '')), 'farming: what you pick up counts right away');
  });
  await page('mini-window', async () => {
    const mini = p.getByRole('group', { name: 'Mini window' });
    for (const name of ['Off', 'Big', 'Small']) {
      await mini.getByRole('button', { name, exact: true }).click();
      await mini.getByRole('button', { name, exact: true, pressed: true }).waitFor();
    }
  });
  await page('bag', async () => {
    await to('Bag');
    await h1('Your bag');
    await p.getByRole('list', { name: 'In your bag' }).getByText('Flame Elementium').waitFor();
    await button('List').click();
    await p.getByRole('rowheader', { name: 'Flame Elementium' }).waitFor();
    await shot('bag-list');
    await button('Cards').click();
    await p.getByRole('searchbox').fill('zzz nothing');
    await p.getByText('No price for').waitFor();
    await p.getByRole('searchbox').fill('');
  });
  await page('own-prices', async () => {
    await to('Prices');
    await h1('Prices');
    await button('Your own prices').click();
    const box = p.getByRole('dialog', { name: 'Your own prices' });
    await box.getByLabel(/^What one .* is worth, in FE$/).first().fill('12');
    await shot('own-prices-typing');
    await box.getByRole('button', { name: 'Save' }).first().click();
    await box.getByText('counts for 12.0 FE now').waitFor();
    await box.getByRole('button', { name: /^Take back/ }).click();
    await box.getByText('Taken back.').waitFor();
    await p.keyboard.press('Escape');
    await box.waitFor({ state: 'detached' });
  });
  await page('maps', async () => {
    await to('Maps');
    await h1('Which maps pay best');
    await p.getByRole('rowheader', { name: /^Glacial Abyss 8-0/ }).waitFor();
    ok(await p.locator('tbody tr').count() === 1, 'maps: all of the night\u2019s maps are one setup');
  });
  await page('builds', async () => { await to('Builds'); await h1('Copy a build'); });
  await page('friends', async () => { await to('Friends'); await h1('Friends'); });
  await page('minigames', async () => {
    await to('Minigames');
    await h1('Minigames');
    await p.getByRole('button', { name: /^Open/ }).first().click();
    await button('Close the board').click();
    await button('Close the board').waitFor({ state: 'detached' });
  });
  await page('setup', async () => {
    await to('Setup');
    await h1(/you’re set/i);
    await button('It’s stuck, help me').click();
    await p.getByRole('dialog').waitFor();
    await shot('setup-stuck');
    await p.keyboard.press('Escape');
    await p.getByRole('dialog').waitFor({ state: 'detached' });
    const size = () => p.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue('--text'));
    const was = await size();
    await p.getByRole('button', { name: /Bigger text in this window/ }).click();
    await p.waitForFunction((was) => getComputedStyle(document.documentElement).getPropertyValue('--text') !== was, was);
    await p.getByRole('button', { name: /Smaller text in this window/ }).click();
    await p.waitForFunction((was) => getComputedStyle(document.documentElement).getPropertyValue('--text') === was, was);
  });
  await page('credits', async () => { await p.getByRole('link', { name: 'Who made the parts' }).click(); await h1('Who made the parts of this'); });
  await page('nights', async () => {
    await to('Farming');
    await button('End session').click();
    await h1('No maps yet');
    await p.locator('main a[href="#/nights"]').first().click();
    await h1('Your nights');
    await p.locator('tbody tr').first().waitFor();
    ok(true, 'nights: the night is kept');
  });
}
