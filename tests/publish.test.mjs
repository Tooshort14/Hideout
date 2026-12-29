// What the button "Run workflow" does, on a machine like GitHub's: nothing can be installed there (now and then its
// lists of packages are missing), and `gh` is a stand-in that writes down what it was asked.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash, generateKeyPairSync, sign } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const here = join(import.meta.dirname, '..');
const command = /^ *(?:- )?run: (?!\|)(.+)$/m.exec(readFileSync(join(here, '.github/workflows/publish.yml'), 'utf8'))?.[1];
const b64 = (x) => Buffer.from(x).toString('base64');

function key(number = 'number12') {
  const { publicKey, privateKey } = generateKeyPairSync('ed25519');
  const raw = publicKey.export({ format: 'der', type: 'spki' }).subarray(-32);
  const pub = b64(`untrusted comment: minisign public key\n${b64(Buffer.concat([Buffer.from('Ed' + number), raw]))}\n`);
  const signed = (file, about) => {
    const first = sign(null, createHash('blake2b512').update(file).digest(), privateKey);
    const second = sign(null, Buffer.concat([first, Buffer.from(about)]), privateKey);
    return b64(`untrusted comment: signature\n${b64(Buffer.concat([Buffer.from('ED' + number), first]))}\ntrusted comment: ${about}\n${b64(second)}\n`);
  };
  return { pub, signed };
}

/** Presses the button. `change` can spoil something first; `out` are the versions that are out already. */
function press({ change = () => {}, out = '' } = {}) {
  const dir = mkdtempSync(join(tmpdir(), 'publish-'));
  const at = (...p) => join(dir, 'work', ...p);
  try {
    for (const d of ['bin', 'work/next', 'work/app']) mkdirSync(join(dir, d), { recursive: true });
    cpSync(join(here, 'tools'), at('tools'), { recursive: true });
    const ours = key();
    const installer = Buffer.from('MZ the installer');
    const w = {
      pub: ours.pub, installer, version: '1.2.3',
      signature: ours.signed(installer, 'timestamp:1\tfile:Hideout_1.2.3_x64-setup.exe\tversion:1.2.3'),
      url: 'https://github.com/Tooshort14/Hideout/releases/download/v1.2.3/Hideout-setup.exe',
    };
    change(w);
    writeFileSync(at('app/update.pub'), w.pub);
    writeFileSync(at('next/Hideout-setup.exe'), w.installer);
    writeFileSync(at('next/latest.json'), JSON.stringify({ version: w.version, notes: 'New.', platforms: { 'windows-x86_64': { signature: w.signature, url: w.url } } }));
    writeFileSync(at('next/source'), 'abc123\n');
    writeFileSync(at('next/whats-new.md'), 'New.\n');
    const program = (name, text) => writeFileSync(join(dir, 'bin', name), `#!/bin/bash\n${text}\n`, { mode: 0o755 });
    for (const name of ['sudo', 'apt-get', 'minisign']) program(name, 'echo "E: Unable to locate package" >&2; exit 100');
    program('gh', `printf '%s\\n' "$*" >> ${dir}/asked\n[ "$1 $2" = "release view" ] || exit 0\n[[ " ${out} " == *" $3 "* ]] || { echo "release not found" >&2; exit 1; }`);
    const r = spawnSync('bash', ['-e', '-c', command ?? 'echo "no command in the workflow"; exit 1'], { cwd: at(), encoding: 'utf8', env: { ...process.env, PATH: `${dir}/bin:${process.env.PATH}`, GH_TOKEN: 'x', GH_REPO: 'Tooshort14/Hideout' } });
    const asked = existsSync(`${dir}/asked`) ? readFileSync(`${dir}/asked`, 'utf8') : '';
    return { ok: r.status === 0, said: r.stdout + r.stderr, made: asked.split('\n').filter((l) => l.startsWith('release create')) };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

const refused = (what, why) => {
  const r = press(what);
  assert.equal(r.ok, false, r.said);
  assert.deepEqual(r.made, []);
  assert.match(r.said, why);
};

test('a good version comes out, with both files, from the source it was made of', () => {
  const r = press();
  assert.ok(r.ok, r.said);
  assert.deepEqual(r.made, ['release create v1.2.3 next/Hideout-setup.exe next/latest.json --target abc123 --title Hideout 1.2.3 --notes-file next/whats-new.md --latest']);
});

test('a changed installer stays in', () => refused({ change: (w) => { w.installer = Buffer.from('MZ another one'); } }, /isn't signed with the project's key/));

test("somebody else's key counts for nothing", () => refused({ change: (w) => { w.signature = key().signed(w.installer, 'version:1.2.3'); } }, /isn't signed with the project's key/));

test('the signature is for one version only', () => refused({ change: (w) => { w.version = '1.2.4'; w.url = w.url.replace('1.2.3', '1.2.4'); } }, /signed as another version/));

test('apps have to find it where it will be', () => refused({ change: (w) => { w.url = w.url.replace('1.2.3', '1.2.2'); } }, /looks in the wrong place/));

test("a version that's out already isn't touched, and pressing twice is no problem", () => {
  const r = press({ out: 'v1.2.3' });
  assert.ok(r.ok, r.said);
  assert.deepEqual(r.made, []);
  assert.match(r.said, /out already/);
});

/** The same button pressed from here, after the owner said yes to a version. `waits` is the one on the branch "next". */
function pressFromHere(yes, { waits = '1.2.3', ends = 'success', out = 'v1.2.3' } = {}) {
  const dir = mkdtempSync(join(tmpdir(), 'publish-'));
  try {
    writeFileSync(join(dir, 'gh'), `#!/bin/bash
printf '%s\\n' "$*" >> ${dir}/asked
case "$*" in
  *contents/latest.json*) echo ${waits} ;;
  *dispatches*) touch ${dir}/pressed ;;
  *publish.yml/runs*) [ -e ${dir}/pressed ] && echo "8 completed ${ends}" || echo "7 completed success" ;;
  *releases/latest*) echo ${out} ;;
esac
`, { mode: 0o755 });
    const r = spawnSync('bash', [join(here, 'tools/release.sh'), 'publish', ...yes], { encoding: 'utf8', env: { ...process.env, PATH: `${dir}:${process.env.PATH}`, PAUSE: '0' } });
    const asked = existsSync(`${dir}/asked`) ? readFileSync(`${dir}/asked`, 'utf8') : '';
    return { ok: r.status === 0, said: r.stdout + r.stderr, pressed: asked.split('\n').filter((l) => l.includes('dispatches')).length };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

test('after a yes the button is pressed once, and it says so when the version is out', () => {
  const r = pressFromHere(['1.2.3']);
  assert.ok(r.ok, r.said);
  assert.equal(r.pressed, 1);
  assert.match(r.said, /Hideout 1\.2\.3 is out/);
});

test('a yes is for one version: another one that waits stays in', () => {
  const r = pressFromHere(['1.2.3'], { waits: '1.2.4' });
  assert.equal(r.ok, false);
  assert.equal(r.pressed, 0);
  assert.match(r.said, /1\.2\.4 waits/);
});

test('without a version nothing happens', () => {
  const r = pressFromHere([]);
  assert.equal(r.ok, false);
  assert.equal(r.pressed, 0);
  assert.match(r.said, /which version/i);
});

test("it never says a version is out when it isn't", () => {
  for (const what of [{ ends: 'failure' }, { out: 'v1.2.2' }]) {
    const r = pressFromHere(['1.2.3'], what);
    assert.equal(r.ok, false, r.said);
    assert.match(r.said, /isn't out/);
  }
});

test('the note is only about this version, not the ones before', () => {
  const r = spawnSync('bash', ['tools/release.sh', 'note'], { cwd: here, encoding: 'utf8' });
  assert.equal(r.status, 0, r.stderr);
  assert.ok(r.stdout.trim().length > 40);
  assert.doesNotMatch(r.stdout, /# \d/);
});
