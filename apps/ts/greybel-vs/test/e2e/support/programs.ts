/**
 * Whether the extension under test runs its WebAssembly programs: set by the `desktop-webassembly` test configuration,
 * whose dist/bin programs can't run, as on Android.
 */
export const RUNS_WEB_ASSEMBLY = typeof process !== 'undefined' && process.env.GREYBEL_TEST_WEB_ASSEMBLY === '1';
