import { fileURLToPath } from 'node:url';

import { chromium, type Page } from 'playwright';
import { preview, type PreviewServer } from 'vite';
import { onTestFinished } from 'vitest';

import type { GitHubRelease } from '../../src/releases.js';

const ROOT = fileURLToPath(new URL('../../', import.meta.url));

/** Releases as GitHub lists them, newest first, with a draft and an older version. */
export const RELEASES: readonly GitHubRelease[] = [
  release('greybel-vs/v3.2.0-draft', true),
  release('greybel-vs/v3.1.0', false, '<h2>Changes</h2><ul><li>A setup page</li></ul>'),
  release('greybel/v0.2.0'),
  release('greybel-vs/v3.0.0'),
  release('greybel-lsp/v0.1.1'),
  release('greyhack-message-hook/v2.0.0')
];

function release(tag: string, draft = false, notes = ''): GitHubRelease {
  return {
    tag_name: tag,
    html_url: `https://github.com/ayecue/greybel-rs/releases/tag/${encodeURIComponent(tag)}`,
    published_at: '2026-11-19T15:42:16Z',
    draft,
    prerelease: false,
    body_html: notes
  };
}

let server: Promise<PreviewServer> | undefined;

/** Starts the test build's preview server once for all tests. */
function startPreviewServer(): Promise<PreviewServer> {
  server ??= preview({ root: ROOT, mode: 'test', logLevel: 'warn', preview: { port: 0, open: false } });

  return server;
}

/** Opens the test site with GitHub's release endpoint stubbed by `status` and `releases`. */
export async function openSite(status = 200, releases: readonly GitHubRelease[] = RELEASES): Promise<Page> {
  const url = (await startPreviewServer()).resolvedUrls?.local[0];

  if (url === undefined) throw new Error('the preview server has no address');

  const browser = await chromium.launch();

  onTestFinished(() => browser.close());

  const page = await browser.newPage({ viewport: { width: 1200, height: 900 } });

  page.on('pageerror', (error) => console.error('page error:', error));
  await page.route('https://api.github.com/**', (route) =>
    route.fulfill({
      status,
      contentType: 'application/json',
      headers: { 'Access-Control-Allow-Origin': '*' },
      body: status === 200 ? JSON.stringify(releases) : '{"message":"API rate limit exceeded"}'
    })
  );
  await page.goto(url);
  await page.locator('h1').waitFor();

  return page;
}
