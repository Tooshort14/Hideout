// The check that runs before Claude may finish (tools/before-done.mjs): three failed tries, then it has to say what's
// wrong. The check itself is a stand-in here, in a project made for the test.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const tool = join(import.meta.dirname, '../tools/before-done.mjs');

function project(t) {
  const dir = mkdtempSync(join(tmpdir(), 'before-done-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const git = (...a) => { const r = spawnSync('git', ['-c', 'user.name=a', '-c', 'user.email=a@a', '-c', 'commit.gpgsign=false', ...a], { cwd: dir, encoding: 'utf8' }); assert.equal(r.status, 0, r.stderr); };
  const app = (text) => writeFileSync(join(dir, 'app.txt'), text);
  git('init', '-q');
  // Good as long as app.txt says so. What it ran is counted outside of what git sees.
  writeFileSync(join(dir, 'check.sh'), 'echo x >> .git/ran\ngrep -q good app.txt || { echo "NO the app is broken"; exit 1; }\n');
  app('good');
  git('add', '-A'); git('commit', '-qm', 'start');
  const run = (what, more = {}, command = ['bash', 'check.sh'], env = {}) => {
    const r = spawnSync('node', [tool, what, ...command], { cwd: dir, encoding: 'utf8', input: JSON.stringify({ session_id: 's1', ...more }), env: { ...process.env, CLAUDE_PROJECT_DIR: dir, ...env } });
    assert.equal(r.status, 0, r.stderr);
    return r.stdout.trim() ? JSON.parse(r.stdout) : {};
  };
  return {
    git, app, dir,
    start: () => run('start'),
    /** Claude wants to finish. `again`: it was sent back already in this turn. */
    finish: (again = false, ...more) => run('finish', { stop_hook_active: again }, ...more),
    ran: () => (existsSync(join(dir, '.git/ran')) ? readFileSync(join(dir, '.git/ran'), 'utf8').length / 2 : 0),
  };
}

test('nothing changed: it may finish, and nothing runs', (t) => {
  const p = project(t);
  p.start();
  assert.deepEqual(p.finish(), {});
  assert.equal(p.ran(), 0);
});

test('a good change passes, and is checked once', (t) => {
  const p = project(t);
  p.start(); p.app('good too');
  assert.deepEqual(p.finish(), {});
  assert.deepEqual(p.finish(), {});
  assert.equal(p.ran(), 1);
});

test('a broken change is sent back with the reason, and passes once it is fixed', (t) => {
  const p = project(t);
  p.start(); p.app('bad');
  const r = p.finish();
  assert.equal(r.decision, 'block');
  assert.match(r.reason, /the app is broken/);
  assert.match(r.reason, /1 of 3/);
  p.app('good again');
  assert.deepEqual(p.finish(true), {});
});

test('committing something broken does not hide it', (t) => {
  const p = project(t);
  p.start(); p.app('bad'); p.git('commit', '-qam', 'broken');
  assert.equal(p.finish().decision, 'block');
});

test('neither does having it lie there, not committed, before the session began', (t) => {
  const p = project(t);
  p.app('bad'); p.start();
  assert.equal(p.finish().decision, 'block');
});

test('neither does a new file', (t) => {
  const p = project(t);
  p.start(); writeFileSync(join(p.dir, 'new.txt'), 'new');
  p.finish();
  assert.equal(p.ran(), 1);
});

test('without a start on record it checks', (t) => {
  const p = project(t);
  p.app('bad');
  assert.equal(p.finish().decision, 'block');
});

test('starting again in the middle keeps the first start', (t) => {
  const p = project(t);
  p.start(); p.app('bad'); p.start();
  assert.equal(p.finish().decision, 'block');
});

test('after three failed tries it has to stop and say what is wrong, and you see it too', (t) => {
  const p = project(t);
  p.start(); p.app('bad 1');
  assert.match(p.finish().reason, /1 of 3.*Fix/s);
  p.app('bad 2');
  assert.match(p.finish(true).reason, /2 of 3.*Fix/s);
  p.app('bad 3');
  const third = p.finish(true);
  assert.equal(third.decision, 'block');
  assert.match(third.reason, /3 of 3/);
  assert.match(third.reason, /Stop fixing/);
  const last = p.finish(true);
  assert.equal(last.decision, undefined);
  assert.match(last.systemMessage, /still fails.*the app is broken/s);
  assert.equal(p.ran(), 3);
});

test('a question after that is answered without another round, but the warning stays', (t) => {
  const p = project(t);
  p.start(); p.app('bad');
  p.finish(); p.finish(true); p.finish(true); p.finish(true);
  const r = p.finish();
  assert.equal(r.decision, undefined);
  assert.match(r.systemMessage, /still fails/);
  assert.equal(p.ran(), 3);
});

test('a new change after that gets three new tries', (t) => {
  const p = project(t);
  p.start(); p.app('bad');
  p.finish(); p.finish(true); p.finish(true); p.finish(true);
  p.app('bad, differently');
  assert.match(p.finish().reason, /1 of 3/);
});

test('a fix after giving up takes the warning away', (t) => {
  const p = project(t);
  p.start(); p.app('bad');
  p.finish(); p.finish(true); p.finish(true);
  p.app('good after all');
  assert.deepEqual(p.finish(true), {});
});

test('a check that takes too long or is not there has failed', (t) => {
  const p = project(t);
  p.start(); p.app('good too');
  assert.match(p.finish(false, ['sleep', '9'], { CHECK_SECONDS: '1' }).reason, /longer than/);
  assert.equal(p.finish(true, ['no-such-program']).decision, 'block');
});
