import { bindings, defineConfig } from 'cf/config';
import * as entrypoint from './worker.js' with { type: 'cf-worker' };

export default defineConfig({
  worker: {
    name: 'hideout-friends',
    compatibilityDate: '2026-12-17',
    entrypoint,
    observability: { logs: { enabled: true, invocationLogs: false }, traces: { enabled: true, headSamplingRate: 0.1 } },
    env: {
      DB: bindings.d1({ name: 'hideout-friends' }),
      // Tries at starting or joining a group, for each address on the internet.
      SLOW: bindings.rateLimit({ namespace: '4815', simple: { limit: 20, period: 60 } }),
    },
  },
});
