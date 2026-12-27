// Writes a pretend night's log to a file, for trying the real app.
import { copyFileSync } from 'node:fs';
import { desk, goodNight } from './desk.mjs';
const d = await desk();
await d.game(...goodNight(31), ['now']);
copyFileSync(`${d.dir}/Torchlight Infinite/UE_game/TorchLight/Saved/Logs/UE_game.log`, process.argv[2]);
await d.close();
