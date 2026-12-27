// Is this installer signed with the project's key, for the version that latest.json names? Hideout asks the same thing
// before it updates itself, so one that isn't would reach nobody.
//
//   node tools/signed.mjs <installer> <latest.json> <the public key>
import { createHash, createPublicKey, verify } from 'node:crypto';
import { readFileSync } from 'node:fs';

const [installer, latest, key] = process.argv.slice(2);
const stop = (why) => { console.log(`::error::${why}`); process.exit(1); };
const bytes = (text) => Buffer.from(text, 'base64');
// Both are minisign's files, each packed into one line.
const lines = (text) => bytes(text).toString().split('\n');

const { version, platforms: { 'windows-x86_64': windows } } = JSON.parse(readFileSync(latest, 'utf8'));
const pub = bytes(lines(readFileSync(key, 'utf8'))[1]); // "Ed", the key's number (8), the key (32)
const [, first, comment, last] = lines(windows.signature); // first: "ED", the key's number (8), the signature (64)
const about = comment.replace(/^trusted comment: /, '');
const signature = bytes(first).subarray(10);

const ours = createPublicKey({ key: Buffer.concat([Buffer.from('302a300506032b6570032100', 'hex'), pub.subarray(10)]), format: 'der', type: 'spki' });
const file = createHash('blake2b512').update(readFileSync(installer)).digest();
if (!verify(null, file, ours, signature) || !verify(null, Buffer.concat([signature, Buffer.from(about)]), ours, bytes(last))) stop("This installer isn't signed with the project's key.");
if (!about.split('\t').includes(`version:${version}`)) stop(`This installer is signed as another version than ${version}: ${about}`);
if (!windows.url.endsWith(`/releases/download/v${version}/Hideout-setup.exe`)) stop(`An app that updates itself looks in the wrong place: ${windows.url}`);
console.log(`Hideout ${version} is signed with the project's key.`);
