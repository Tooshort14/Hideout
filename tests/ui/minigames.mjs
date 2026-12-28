// The minigame helpers in a real browser: real pictures of the game go in, advice and rings come out.
import { existsSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { join } from 'node:path';
import { desk, done, ok, samples, shots } from './desk.mjs';

const T = `${samples}/tli-tools/apps/warden/ts/tests/fixtures/`;
const V = `${samples}/vorax-solver-rs/fixtures/frames/`;
const d = await desk({ env: { PRICES: process.env.PRICES ?? '' } });
const wait = async (test, ms = 60000) => { const end = Date.now() + ms; while (Date.now() < end) { const v = await d.call('minigame'); if (test(v)) return v; await new Promise((r) => setTimeout(r, 120)); } throw new Error(`never came: ${JSON.stringify(await d.call('minigame')).slice(0, 400)}`); };
/** The rings over the picture they were made for. */
const over = async (page, picture, name) => {
  const file = join(shots, `${name}-rings.png`);
  await page.screenshot({ path: file, omitBackground: true });
  execFileSync('convert', [picture, '-resize', '1280x720!', file, '-composite', join(shots, `${name}.png`)]);
};

console.log('The page');
const page = await d.open('#/minigames');
await d.game(['new', 0], ['log', true]);
ok(await page.getByLabel('Vorax').isDisabled(), 'the helpers start switched off');
await page.screenshot({ path: join(shots, 'minigames-off.png'), fullPage: true });
await page.getByLabel('Let the minigame helpers read my screen').check();
await page.locator('input:not([disabled])').nth(1).waitFor();
ok(await page.getByLabel('Vorax').isEnabled(), 'and one tick turns them on');
await page.getByLabel('Intern Shelley level').selectOption('4');
await page.getByRole('button', { name: 'Things to sell' }).click();
const set = await d.call('settings');
ok(set.helpers.on && set.helpers.shelley === 4 && set.helpers.sea === 'sell', 'its choices are kept');
await page.getByLabel('Tartarus').uncheck();
ok((await d.call('settings')).helpers.skip.includes('tartarus'), 'one minigame can be left out');
await page.getByLabel('Tartarus').check();
ok((await d.call('settings')).helpers.skip.length === 0, 'and put back');
await page.getByLabel('Circle the best pick on your game screen').uncheck();
ok((await d.call('settings')).helpers.rings === false && await page.getByText('A light blue circle goes around it, right on top of the game').isVisible(), 'the circles can be switched off, and it says what they are');
await page.getByLabel('Circle the best pick on your game screen').check();

const helper = await d.open('#/over/helper', { width: 620, height: 980 });
const marks = await d.open('#/over/marks', { width: 1280, height: 720 });
if (existsSync(T)) {
  console.log('Tartarus');
  await d.game(['picture', `${T}s16-three-way-day15-1440p.png`], ['view', 'S16BoardMain', true]);
  await helper.waitForSelector('text=How many days are left?', { timeout: 60000 });
  ok(await marks.locator('.ring').count() === 0, 'nothing is ringed while it has to ask');
  await helper.locator('.panel').screenshot({ path: join(shots, 'helper-days.png') });
  await helper.getByRole('button', { name: '5 days left', exact: true }).click();
  await wait((v) => v.marks?.length === 1);
  await helper.waitForSelector('text=Replace the Magic Mammoth in 07');
  ok(true, 'told the days, it goes on');
  const pic = `${T}s16-six-way-day18-1440p.png`;
  await d.game(['picture', pic]);
  await helper.waitForSelector('text=Consume the Legendary Alpha Wolf in 16', { timeout: 60000 });
  await wait((v) => v.marks?.length === 1);
  ok(await marks.locator('.ring').count() === 1, 'one ring on the game');
  const box = await marks.locator('.ring').boundingBox();
  ok(Math.abs(box.x + box.width / 2 - 410) < 20 && Math.abs(box.y + box.height / 2 - 562) < 30, `on the Consume button (${Math.round(box.x + box.width / 2)}, ${Math.round(box.y + box.height / 2)})`);
  ok(await helper.locator('.lines p').count() === 4, 'four choices with their numbers');
  await helper.locator('.panel').screenshot({ path: join(shots, 'helper-tartarus.png') });
  await over(marks, pic, 'tartarus');
  await d.game(['picture', `${T}s16-consume-or-end-day12-1440p.png`]);
  await helper.waitForSelector('text=Can’t read every choice', { timeout: 60000 });
  ok(await marks.locator('.ring').count() === 0 && await helper.locator('.lines p').count() === 0, 'a half-read screen gets no advice');
  await helper.locator('.panel').screenshot({ path: join(shots, 'helper-unread.png') });
  await d.game(['view', 'S16BoardMain', false]);
  await wait((v) => !v.shown);
  ok(await helper.locator('.panel').count() === 0, 'it goes away with the board');
}
if (existsSync(V)) {
  console.log('Vorax');
  const pic = `${V}board-012.png`;
  await d.game(['picture', pic], ['view', 'S13GamePlayMain', true]);
  const v = await wait((x) => x.marks?.length > 1);
  ok(v.advice.headline.startsWith('Take Digestive Enzyme Solution on tank'), v.advice.headline);
  await helper.waitForSelector('text=Digestive Enzyme Solution');
  ok(await marks.locator('.ring').count() === v.marks.length, 'the card and its tank are ringed');
  await helper.locator('.panel').screenshot({ path: join(shots, 'helper-vorax.png') });
  await over(marks, pic, 'vorax');
  await helper.getByRole('button', { name: 'Hide' }).click();
  ok(!(await d.call('minigame')).shown, 'Hide hides it');
  await d.game(['view', 'S13GamePlayMain', false]);
}

console.log('Void Sea, on a made-up screen');
{
  // There is no real picture of this one here: the words and places are the game's, the looks are not.
  const card = (x, side, text) => `<div style="position:absolute;left:${x - 210}px;top:826px;width:420px;text-align:center"><b style="font-size:27px;color:#e8d08a">Whisper of ${side}</b><p style="font-size:21px;margin:22px 0 0;line-height:1.3">${text}</p></div>`;
  const own = ['+9% Void Sea Treasure base drop quantity', '+28% chance for Hero Memories to appear among Void Sea Treasures\u2019 base drops'];
  const screen = await d.context.newPage();
  await screen.setViewportSize({ width: 2560, height: 1440 });
  await screen.setContent(`<body style="margin:0;background:linear-gradient(#0d1424,#1a2440);color:#eef;font-family:'DejaVu Sans',sans-serif">
    <p style="position:absolute;left:1180px;top:340px;width:200px;text-align:center;font-size:28px;margin:0">Switch</p>
    ${card(826, 'Armament', 'Void Sea Treasures drop <b>3</b> additional Hero Memory(s)')}
    ${card(1280, 'Wonder', '<b>+49%</b> Void Sea Treasure Drop Rarity')}
    ${card(1734, 'Wealth', '<b>+35%</b> additional Memory Scrap drop quantity')}
    <p style="position:absolute;left:1080px;top:1240px;width:400px;text-align:center;font-size:24px">Select a Seal Whisper</p>
    <div style="position:absolute;left:2090px;top:250px;width:430px"><p style="font-size:26px">Seal Whispers Owned</p><p style="font-size:26px">2 / 6</p>${own.map((o) => `<p style="font-size:21px;line-height:1.35;margin:26px 0">${o}</p>`).join('')}</div></body>`);
  const pic = join(shots, 'made-up-void-sea.png');
  await screen.screenshot({ path: pic });
  await screen.close();
  await d.call('settings.set', { helpers: { sea: 'memories' } });
  await d.game(['picture', pic], ['view', 'VoidPort', true]);
  const v = await wait((x) => x.advice?.headline);
  ok(v.advice.headline === 'Take the middle card', `${v.advice.headline}. ${v.advice.why}`);
  ok(v.advice.doubt === null && v.advice.choices.length === 3, `it read all three and what is owned ${JSON.stringify(v.advice.choices)}`);
  await helper.waitForSelector('text=Take the middle card');
  await helper.locator('.panel').screenshot({ path: join(shots, 'helper-void-sea.png') });
  await over(marks, pic, 'void-sea');
  await d.game(['view', 'VoidPort', false]);
  await wait((x) => !x.shown);
}

console.log('Arcana, filled in by hand');
await page.getByRole('button', { name: 'Open the board' }).first().click();
const board = page.getByLabel('Arcana board');
await board.getByRole('button', { name: 'The die shows 3' }).waitFor();
await board.getByRole('button', { name: 'Trap', exact: true }).click();
await board.getByRole('button', { name: /^Cell 3:/ }).click();
await board.getByRole('button', { name: /^Cell 7:/ }).click();
await board.getByLabel('What to put on the board').getByRole('button', { name: 'Gold' }).first().click();
await board.getByRole('button', { name: /^Cell 4:/ }).click();
await board.getByRole('button', { name: 'Raises chests up to purple' }).click();
await board.getByRole('button', { name: /^Cell 9:/ }).click();
ok(await board.getByRole('button', { name: 'Cell 4: Gold chest' }).count() === 1, 'a gold chest on cell 4');
await board.getByRole('button', { name: 'Add a note', exact: true }).click();
await board.getByLabel('Add a note').getByRole('button', { name: 'Move 2' }).click();
await board.getByLabel('Add a note').getByRole('button', { name: 'Even' }).click();
await board.getByRole('button', { name: 'Done adding' }).click();
await board.getByRole('button', { name: 'The die shows 3' }).click();
await board.getByText('Use the die, to cell 4, a gold chest').first().waitFor();
ok(true, 'the die onto the gold chest is best');
await page.screenshot({ path: join(shots, 'arcana-page.png'), fullPage: true });
await helper.waitForSelector('.path-board');
await helper.locator('.panel').screenshot({ path: join(shots, 'helper-arcana.png') });
await board.getByRole('button', { name: /^I did this: Use the die/ }).click();
await board.getByRole('button', { name: /^Cell 4, you are here/ }).waitFor();
ok(await board.getByText('1 of 7').count() === 1, 'the chest is yours');
ok(await board.getByText('What does the die show?').count() === 1, 'it asks for the die again');
await board.getByRole('button', { name: 'New board' }).click();
await board.getByText('Start over with an empty board?').waitFor();
await board.getByRole('button', { name: 'New board' }).click();
await board.getByText('0 of 7').waitFor();
ok(true, 'a new board starts empty');

console.log('Mistville, filled in by hand');
await page.getByRole('button', { name: 'Open the board' }).click();
const mist = page.getByLabel('Mistville board');
await mist.getByRole('button', { name: /^C4:/ }).click();
await mist.getByRole('button', { name: /^C5:/ }).click();
await mist.getByRole('button', { name: 'Sanatorium' }).click();
await mist.getByRole('button', { name: /^D4:/ }).click();
await mist.getByRole('button', { name: 'D4: Sanatorium' }).waitFor();
const day = (await d.call('minigame')).day;
ok(day.sanity === 120 - 3 - 3 + 6, `Sanity follows what you open (${day.sanity})`);
await page.screenshot({ path: join(shots, 'mistville-page.png'), fullPage: true });
await helper.waitForSelector('.mist-board');
await helper.locator('.panel').screenshot({ path: join(shots, 'helper-mistville.png') });
await mist.getByRole('button', { name: 'Clock Tower' }).click();
await mist.getByRole('button', { name: /^B5:/ }).click();
await mist.getByRole('button', { name: 'I went in, next day' }).click();
await page.waitForFunction(() => !document.querySelector('.mist-board .known:not(:nth-child(13))'));
ok((await d.call('minigame')).day.day === 2, 'the next day starts');
await page.getByRole('button', { name: 'Save a picture of the board' }).click();
await page.getByText('1 picture so far').waitFor();
ok(true, 'a picture is kept for later');
await page.getByRole('button', { name: 'Close the board' }).click();
ok(!(await d.call('minigame')).shown, 'and the board closes');
await page.screenshot({ path: join(shots, 'minigames.png'), fullPage: true });
ok(d.errors.length === 0, `no errors in the browser ${d.errors.join(' | ')}`);
await d.close();
done();
