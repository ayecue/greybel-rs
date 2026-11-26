import { mergeConfig } from 'vitest/config';

import { vitest } from '../config.ts';

// A poll waits for an event of the page, which parallel test files and a busy machine delay, so it may take up to half
// of a test's time; a failed poll then names its condition before the test times out.
export default mergeConfig(vitest, { test: { testTimeout: 60_000, expect: { poll: { timeout: 30_000 } } } });
