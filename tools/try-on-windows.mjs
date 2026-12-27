// Waits until GitHub's Windows PC has tried the commit you're at, says how it went, and puts the pictures in
// out/windows. The commit has to be pushed: `node tools/try-on-windows.mjs`. Takes ten minutes or so.
// Ends with an error unless that very commit was tried and everything was good.
import { spawnSync } from 'node:child_process';
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const root = join(import.meta.dirname, '..'), out = join(root, 'out/windows');
const run = (program, ...args) => { const r = spawnSync(program, args, { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 }); if (r.status !== 0) throw new Error(`${program} ${args[0]}: ${r.stderr || r.stdout}`); return r.stdout; };
const api = (path) => JSON.parse(run('gh', 'api', `repos/Tooshort14/Hideout/${path}`));
const stop = (why) => { console.error(why); process.exit(1); };

if (run('git', 'status', '--porcelain').trim()) stop('There are changes that aren\u2019t committed. Windows would try something else than what\u2019s here.');
const commit = run('git', 'rev-parse', 'HEAD').trim();
rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });

const end = Date.now() + 55 * 60000, begun = Date.now();
let last, state = '';
for (;;) {
  try { last = api(`actions/workflows/try-on-windows.yml/runs?head_sha=${commit}&per_page=1`).workflow_runs[0]; } catch (e) { if (Date.now() > end) throw e; }
  if (last?.status === 'completed') break;
  if (!last && Date.now() - begun > 180000) stop(`Nothing tried ${commit} on Windows. Is it pushed, to a branch claude/..., and does it change the app?`);
  if (Date.now() > end) stop(`Still not done: ${last?.html_url}`);
  if ((last?.status ?? 'waiting') !== state) console.log(state = last?.status ?? 'waiting', last?.html_url ?? '');
  await new Promise((r) => setTimeout(r, 15000));
}
let pictures = 0;
for (const job of api(`actions/runs/${last.id}/jobs`).jobs) {
  // It never started, because of what went wrong before it. There's no log then.
  if (job.conclusion === 'skipped') { console.log(`${job.name}: never started`); continue; }
  const log = run('gh', 'api', `repos/Tooshort14/Hideout/actions/jobs/${job.id}/logs`), found = {};
  for (const [, name, part] of log.matchAll(/ PICTURE ([\w-]+\.png) (\S+)/g)) (found[name] ??= []).push(part);
  for (const [name, parts] of Object.entries(found)) { writeFileSync(join(out, name), Buffer.from(parts.join(''), 'base64')); pictures++; }
  const said = log.split('\n').map((l) => l.replace(/^\S+Z /, '').trimEnd());
  if (job.name === 'try') console.log(said.filter((l) => /^ {2}(ok|NO) |FAILED$|^all good$/.test(l)).join('\n'));
  if (job.conclusion !== 'success') console.log(`${job.name}: ${job.conclusion}\n${said.filter((l) => /##\[error\]|^error|Error:|panicked|^Can't/.test(l)).slice(0, 15).join('\n')}`);
}
console.log(`${last.conclusion} on Windows, ${commit.slice(0, 7)}, ${pictures} pictures in out/windows, ${last.html_url}`);
process.exit(last.conclusion === 'success' && pictures > 0 ? 0 : 1);
