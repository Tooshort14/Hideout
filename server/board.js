// Runs the real server code on this machine, for tests and for trying the app: `node board.js [port]`.
import { readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { convertV4MiniflareOptions, Miniflare } from 'miniflare';

export async function board(port, slow = false) {
  const here = (f) => fileURLToPath(new URL(f, import.meta.url));
  const mf = new Miniflare({
    ...convertV4MiniflareOptions({ name: 'hideout-friends', modules: true, script: readFileSync(here('worker.js'), 'utf8'), compatibilityDate: '2026-12-17', d1Databases: { DB: 'friends' }, ratelimits: slow ? { SLOW: { namespace_id: '1', simple: { limit: 20, period: 60 } } } : undefined, port, host: '127.0.0.1' }),
    telemetry: { enabled: false },
  });
  const db = await mf.getD1Database('DB');
  const all = readdirSync(here('migrations')).sort().map((f) => readFileSync(here(`migrations/${f}`), 'utf8')).join('\n');
  for (const s of all.replace(/^--.*$/gm, '').split(';').map((x) => x.trim()).filter(Boolean)) await db.prepare(s).run();
  return { url: String(await mf.ready).replace(/\/$/, ''), db, stop: () => mf.dispose() };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const b = await board(Number(process.argv[2]) || 0);
  console.log(b.url);
  // Ends with whatever started it, and takes the simulator along.
  const end = () => void b.stop().then(() => process.exit());
  process.on('SIGINT', end).on('SIGTERM', end);
  if (!process.stdin.isTTY) process.stdin.on('end', end).resume();
}
