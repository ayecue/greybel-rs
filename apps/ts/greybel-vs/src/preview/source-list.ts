import { Output } from 'greybel-io-web';

import type { TerminalLineLimits } from '../project';

export interface PreviewOutput {
  show(entries: Output[]): void;
}

/** What a source list reports: entries a source shows, and a change of the sources or the selection. */
export interface SourceListObserver {
  onEntries(source: PreviewSource, entries: Output[]): void;
  onChange(): void;
}

/**
 * The output of one run or debug session, stored from its last clear on, so selecting the source shows it again.
 */
export class PreviewSource implements PreviewOutput {
  /** Entries a source stores; older ones are dropped, as the game drops old lines. */
  static readonly MAX_ENTRIES = 10_000;

  readonly id: number;
  readonly label: string;
  readonly lineLimits: TerminalLineLimits | undefined;
  readonly entries: Output[] = [];
  isRunning = true;
  readonly #list: PreviewSourceList;

  constructor(id: number, label: string, lineLimits: TerminalLineLimits | undefined, list: PreviewSourceList) {
    this.id = id;
    this.label = label;
    this.lineLimits = lineLimits;
    this.#list = list;
  }

  show(entries: Output[]): void {
    for (const entry of entries) {
      if (entry instanceof Output.Clear) this.entries.length = 0;
      this.entries.push(entry);
    }

    if (this.entries.length > PreviewSource.MAX_ENTRIES) {
      this.entries.splice(0, this.entries.length - PreviewSource.MAX_ENTRIES);
    }

    this.#list.observer.onEntries(this, entries);
  }

  /** Marks the run or session ended; the list retains its output until newer sources replace it. */
  end(): void {
    this.isRunning = false;
    this.#list.removeEndedSources();
  }
}

/** The sources of the output preview and the one it shows, by default the newest. */
export class PreviewSourceList {
  /** Sources stored at most; the oldest ended ones go first. */
  static readonly MAX_SOURCES = 8;

  readonly observer: SourceListObserver;
  readonly #sources: PreviewSource[] = [];
  #current: PreviewSource | null = null;
  #nextId = 1;

  constructor(observer: SourceListObserver) {
    this.observer = observer;
  }

  /** The stored sources, the oldest first. */
  get sources(): readonly PreviewSource[] {
    return this.#sources;
  }

  get current(): PreviewSource | null {
    return this.#current;
  }

  /** Adds and selects the source of a run or debug session of `name`, numbered while one of that name runs. */
  create(name: string, lineLimits: TerminalLineLimits | undefined): PreviewSource {
    const sameName = this.#sources.filter((source) => source.label === name || source.label.startsWith(`${name} #`));
    const label = sameName.some((source) => source.isRunning) ? `${name} #${sameName.length + 1}` : name;
    const source = new PreviewSource(this.#nextId++, label, lineLimits, this);

    this.#sources.push(source);
    this.#current = source;
    this.removeEndedSources();

    return source;
  }

  /** Selects the source `id`; returns whether the selection changed. */
  select(id: number): boolean {
    const source = this.#sources.find((candidate) => candidate.id === id);

    if (source === undefined || source === this.#current) return false;
    this.#current = source;
    this.observer.onChange();

    return true;
  }

  /** Removes the oldest ended sources past `MAX_SOURCES`, except the selected one. */
  removeEndedSources(): void {
    for (let index = 0; this.#sources.length > PreviewSourceList.MAX_SOURCES && index < this.#sources.length;) {
      const source = this.#sources[index]!;

      if (source.isRunning || source === this.#current) index++;
      else this.#sources.splice(index, 1);
    }

    this.observer.onChange();
  }
}
