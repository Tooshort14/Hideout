// Prints the pictures of try.mjs as text, for tools/try-on-windows.mjs to put together again.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
const dir = join(import.meta.dirname, '../../out/windows');
for (const f of existsSync(dir) ? readdirSync(dir).filter((f) => f.endsWith('.png')) : []) {
  for (const part of readFileSync(join(dir, f)).toString('base64').match(/.{1,8000}/g) ?? []) console.log(`PICTURE ${f} ${part}`);
}
