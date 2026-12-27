// The quick look at every page, for tests/quick.sh. The long tests look much closer.
import { desk, done, goodNight, ok, shots } from './desk.mjs';
import { walk } from './walk.mjs';

const d = await desk();
const p = await d.open('#/farm');
p.setDefaultTimeout(5000);
await d.game(...goodNight(31));
await p.waitForTimeout(600);
await walk(p, { ok, game: d.game, shot: (name) => p.screenshot({ path: `${shots}/quick-${name}.png` }) });
ok(d.errors.length === 0, `no errors on the pages ${d.errors.join(' | ')}`);
await d.close();
done();
