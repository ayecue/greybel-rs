import { useEffect, useState } from 'preact/hooks';

import { PRODUCTS, REPOSITORY, type ProductRelease, type ReleaseFeed } from './releases.js';

const REPOSITORY_URL = `https://github.com/${REPOSITORY}`;
const LOGO_URL = 'https://greybel-assets.fra1.digitaloceanspaces.com/brand/greybel-logo.png';

interface Resource {
  readonly title: string;
  readonly description: string;
  readonly url: string;
  readonly action: string;
}

const RESOURCES: readonly Resource[] = [
  {
    title: 'Web editor',
    description: 'Write, run and debug GreyScript in the browser, in a simulated Grey Hack world, and share projects.',
    url: 'https://editor.greyscript.org',
    action: 'Open the editor'
  },
  {
    title: 'API reference',
    description: 'Every GreyScript type and function, with signatures and examples you can run.',
    url: 'https://documentation.greyscript.org',
    action: 'Open the reference'
  },
  {
    title: 'Scripting guide',
    description: 'GreyScript from values and functions to classes, types and the Greybel syntax features.',
    url: 'https://documentation.greyscript.org/?tab=guide',
    action: 'Read the guide'
  }
];

type ReleaseState =
  | { readonly kind: 'loading' }
  | { readonly kind: 'loaded'; readonly releases: readonly ProductRelease[] }
  | { readonly kind: 'failure'; readonly message: string };

export function HomePage({ feed }: { feed: ReleaseFeed }) {
  const [state, setState] = useState<ReleaseState>({ kind: 'loading' });

  useEffect(() => {
    feed.load().then(
      (releases) => setState({ kind: 'loaded', releases }),
      (error: unknown) => setState({ kind: 'failure', message: error instanceof Error ? error.message : String(error) })
    );
  }, [feed]);

  return (
    <>
      <header class="hero">
        <img class="logo" src={LOGO_URL} alt="" width={72} height={72} />
        <div>
          <h1>GreyScript</h1>
          <p>Tools for writing GreyScript, the scripting language of Grey Hack.</p>
        </div>
      </header>
      <main>
        <section aria-labelledby="start">
          <h2 id="start">Start here</h2>
          <div class="resources">
            {RESOURCES.map((resource) => (
              <a key={resource.url} class="card resource" href={resource.url}>
                <h3>{resource.title}</h3>
                <p>{resource.description}</p>
                <span class="action">{resource.action} →</span>
              </a>
            ))}
          </div>
        </section>
        <section aria-labelledby="downloads">
          <h2 id="downloads">Downloads</h2>
          <ReleaseList state={state} />
        </section>
      </main>
      <footer>
        <a href={REPOSITORY_URL}>Greybel on GitHub</a>
        <span>An unofficial project; Grey Hack belongs to its developers.</span>
      </footer>
    </>
  );
}

function ReleaseList({ state }: { state: ReleaseState }) {
  if (state.kind === 'loading') return <p class="note">Reading the latest releases from GitHub…</p>;

  const releases = state.kind === 'loaded' ? state.releases : [];

  return (
    <>
      {state.kind === 'failure' ? (
        <p class="note">
          The latest releases couldn't be read from GitHub ({state.message}). They are listed on{' '}
          <a href={`${REPOSITORY_URL}/releases`}>GitHub</a>.
        </p>
      ) : null}
      <div class="products">
        {PRODUCTS.map((product) => {
          const release = releases.find((candidate) => candidate.product === product);

          return (
            <article key={product.tagPrefix} class="card product" aria-label={product.title}>
              <header>
                <h3>{product.title}</h3>
                {release === undefined ? null : (
                  <a class="version" href={release.url}>
                    {release.version}
                  </a>
                )}
              </header>
              <p>{product.description}</p>
              {release?.date == null ? null : (
                <p class="note">
                  Released{' '}
                  <time dateTime={release.date.toISOString()}>
                    {release.date.toLocaleDateString(undefined, { dateStyle: 'medium' })}
                  </time>
                </p>
              )}
              <div class="links">
                {product.links.map((link) => (
                  <a key={link.url} href={link.url}>
                    {link.label}
                  </a>
                ))}
                <a href={release?.url ?? `${REPOSITORY_URL}/releases`}>
                  {release === undefined ? 'Releases' : 'Release and downloads'}
                </a>
              </div>
              {release === undefined || release.notesHtml === '' ? null : (
                <details>
                  <summary>Release notes</summary>
                  <div class="notes" dangerouslySetInnerHTML={{ __html: release.notesHtml }} />
                </details>
              )}
            </article>
          );
        })}
      </div>
    </>
  );
}
