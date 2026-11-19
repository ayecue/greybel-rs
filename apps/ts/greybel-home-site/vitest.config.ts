import { mergeConfig } from 'vitest/config';

import { vitest } from '../config.ts';

// Each test drives Chromium.
export default mergeConfig(vitest, { test: { testTimeout: 30_000 } });
