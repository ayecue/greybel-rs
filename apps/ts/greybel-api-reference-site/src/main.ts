import { ReferenceTab, openApiReference } from 'greybel-api-reference-web';
import wasm from 'greybel-api-reference-web/greybel-api-reference-web.wasm?url';

/** Local-storage key for reference tags excluded between visits. */
const EXCLUDED_TAGS = 'excludedTags';

/** The title and description of each tab, which the page shows to search engines and in its tab. */
const TAB_METADATA: Readonly<Record<ReferenceTab, { readonly title: string; readonly description: string }>> = {
  [ReferenceTab.Api]: {
    title: 'GreyScript API Reference – Grey Hack Scripting Documentation',
    description:
      'Unofficial GreyScript documentation for Grey Hack: every type and function with signatures, descriptions and runnable examples, and a scripting guide.'
  },
  [ReferenceTab.Guide]: {
    title: 'GreyScript Scripting Guide – Grey Hack Scripting Documentation',
    description:
      'A GreyScript guide for Grey Hack: values, functions, maps and lists, classes, types and the Greybel syntax features, with runnable examples.'
  }
};

/** The documentation page: the API reference with the selected tab in the address and in the page metadata. */
class ReferencePage {
  readonly #document: Document;

  constructor(document: Document) {
    this.#document = document;
  }

  open(): void {
    const address = new URL(this.#document.location.href);
    const root = this.#document.getElementById('reference')!;
    const excludedTagsJson = window.localStorage.getItem(EXCLUDED_TAGS);
    const tab = address.searchParams.get('tab') === ReferenceTab.Guide ? ReferenceTab.Guide : ReferenceTab.Api;

    this.#showMetadata(tab);
    root.replaceChildren();
    openApiReference(root, {
      wasm,
      documentationUrl: new URL(address.pathname, address.origin).toString(),
      query: address.searchParams.get('filter') ?? undefined,
      excludedTags: excludedTagsJson === null ? undefined : (JSON.parse(excludedTagsJson) as string[]),
      onExcludedTagsChange: (tags) => window.localStorage.setItem(EXCLUDED_TAGS, JSON.stringify(tags)),
      tab,
      anchor: address.hash === '' ? undefined : decodeURIComponent(address.hash.slice(1)),
      onTabChange: (next) => this.#showTab(next),
      repositoryUrl: 'https://github.com/ayecue/greybel-rs',
      logoUrl: 'https://greybel-assets.fra1.digitaloceanspaces.com/brand/greybel-logo.png'
    });
  }

  /** Stores the selected tab in the URL: `?tab=guide` for the guide; no parameter for the default API tab. */
  #showTab(tab: ReferenceTab): void {
    const url = new URL(this.#document.location.href);

    if (tab === ReferenceTab.Guide) url.searchParams.set('tab', tab);
    else url.searchParams.delete('tab');
    window.history.replaceState(null, '', url);
    this.#showMetadata(tab);
  }

  #showMetadata(tab: ReferenceTab): void {
    const { title, description } = TAB_METADATA[tab];
    const canonical = new URL(this.#document.location.origin);

    if (tab === ReferenceTab.Guide) canonical.searchParams.set('tab', tab);

    this.#document.title = title;
    this.#document.querySelector('meta[name="description"]')?.setAttribute('content', description);
    this.#document.querySelector('meta[property="og:title"]')?.setAttribute('content', title);
    this.#document.querySelector('link[rel="canonical"]')?.setAttribute('href', canonical.toString());
  }
}

new ReferencePage(document).open();
