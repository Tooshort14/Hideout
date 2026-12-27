// Makes a folder for the real app to start from, with one build in it: node make-desk.mjs <TOB1 file> <folder>
import { cpSync, readFileSync } from 'node:fs';
import { desk } from './desk.mjs';
const d = await desk();
await d.call('build.import', { text: readFileSync(process.argv[2], 'utf8') });
cpSync(`${d.dir}/data`, process.argv[3], { recursive: true });
await d.close();
