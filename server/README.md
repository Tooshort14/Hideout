# The friends board

One small Cloudflare Worker (`worker.js`) with a D1 database. It keeps what members of a group chose to share: a name, the FE of the last days, lucky drops, the map they are in, the prices they check in the game, which maps they run and what those make, and builds. No email addresses, no passwords. Each member has a key that only their app knows; the server keeps its fingerprint. Hiding erases your numbers, maps and price checks, leaving erases everything you shared.

- `npm test` runs the tests against the real server code on this machine.
- `npm start` runs it on this machine, to try the app with: `FRIENDS=http://127.0.0.1:4690`.
- `npm run check` builds it and goes through a deploy without doing one.

Putting it online, once:

1. `npx cf auth login`
2. `npm run deploy` makes the database and the Worker, and prints the address.
3. `npx cf d1 migrations apply <database id>` makes the tables. Do it again, before deploying, when there's a new file in `migrations`.
4. Build the app with that address: `HIDEOUT_FRIENDS=https://... tools/build-windows.sh`.
