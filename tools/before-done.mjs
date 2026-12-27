// Runs the quick check when Claude wants to finish, and sends it back if that fails. After three failed tries it has to
// stop and say what's wrong. `.claude/settings.json` calls it:
//
//   node tools/before-done.mjs start                    a session begins: remembers the last commit
//   node tools/before-done.mjs finish bash tests/quick.sh
//
// Nothing changed since the start, or since the check last passed: nothing runs.
import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const TRIES = 3;
/** Less than the timeout in .claude/settings.json: a hook that is cut off there lets everything through. */
const SECONDS = Number(process.env.CHECK_SECONDS ?? 1080);

const root = process.env.CLAUDE_PROJECT_DIR ?? join(import.meta.dirname, '..');
const [what, ...check] = process.argv.slice(2);
const asked = JSON.parse(readFileSync(0, 'utf8') || '{}');

function git(args, env = {}) {
  const r = spawnSync('git', args, { cwd: root, encoding: 'utf8', env: { ...process.env, ...env } });
  if (r.status !== 0) throw new Error(`git ${args[0]}: ${r.stderr}`);
  return r.stdout.trim();
}

/** All files as they are now, committed or not, as one number. */
function now() {
  const dir = mkdtempSync(join(tmpdir(), 'before-done-'));
  try {
    const index = join(dir, 'index'), real = resolve(root, git(['rev-parse', '--git-path', 'index']));
    if (existsSync(real)) copyFileSync(real, index);
    git(['add', '-A'], { GIT_INDEX_FILE: index });
    return git(['write-tree'], { GIT_INDEX_FILE: index });
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

const folder = resolve(root, git(['rev-parse', '--git-path', 'before-done']));
const file = join(folder, `${String(asked.session_id ?? 'none').replace(/[^\w-]/g, '_')}.json`);
const known = existsSync(file) ? JSON.parse(readFileSync(file, 'utf8')) : null;
const keep = (state) => { mkdirSync(folder, { recursive: true }); writeFileSync(file, JSON.stringify(state)); };
const answer = (a) => console.log(JSON.stringify(a));
const still = (said) => answer({ systemMessage: `The quick check still fails. This isn't done.\n\n${said}` });

/** `good`: the last state that needs no check. `tries`: failed ones in a row. `gaveUp`: what was wrong, and with what. */
function finish() {
  const s = known ?? { good: null, tries: 0, gaveUp: null }, is = now();
  if (is === s.good) return keep({ good: is, tries: 0, gaveUp: null });
  if (s.gaveUp?.is === is) return still(s.gaveUp.said);
  // Your next message is a new start.
  if (!asked.stop_hook_active) { s.tries = 0; s.gaveUp = null; }

  const r = spawnSync(check[0], check.slice(1), { cwd: root, encoding: 'utf8', timeout: SECONDS * 1000, maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'pipe'] });
  if (r.status === 0) return keep({ good: is, tries: 0, gaveUp: null });
  const why = r.error?.code === 'ETIMEDOUT' ? `It took longer than ${SECONDS} seconds.\n` : r.error ? `${r.error.message}\n` : '';
  const said = (why + `${r.stdout ?? ''}${r.stderr ?? ''}`.trim().slice(-6000)).trim();
  if (s.gaveUp) { keep({ ...s, gaveUp: { is, said } }); return still(said); }

  s.tries++;
  if (s.tries >= TRIES) s.gaveUp = { is, said };
  keep(s);
  const next = s.gaveUp
    ? 'Stop fixing and change nothing more. Tell the user, in a few short and plain sentences, that it is NOT done: what is wrong, what you tried, and one question about what to do next.'
    : 'Fix the cause and finish again: the check runs again by itself. Never skip, delete or soften a test to get through.';
  answer({ decision: 'block', reason: `The quick check failed, try ${s.tries} of ${TRIES}. ${next}\n\n${said}` });
}

if (what === 'start') { if (!known) keep({ good: git(['rev-parse', 'HEAD^{tree}']), tries: 0, gaveUp: null }); }
else if (what === 'finish' && check.length) finish();
else { console.error('before-done.mjs start | finish <the check>'); process.exit(1); }
