import { Output } from 'greybel-io-web';
import { BinaryReader, BinaryWriter } from 'typecast-binary';

import type { JobOutput } from '../jobs/job';
import type { TerminalLineLimits } from '../project';

export interface PreviewOutput {
  show(entries: Output[]): void;
}

export interface SourceListObserver {
  handleEntries(source: PreviewSource, entries: Output[]): void;
  handleChange(): void;
}

export class PreviewSource implements PreviewOutput {
  /** Older entries are dropped, as the game drops old lines. */
  static readonly MAX_ENTRIES = 10_000;
  static readonly MAX_STORED_ENTRIES = 2_000;

  readonly id: number;
  readonly label: string;
  readonly lineLimits: TerminalLineLimits | undefined;
  readonly entries: Output[] = [];
  isActive = true;
  readonly #list: PreviewSourceList;
  readonly #storedEntries: Output[] = [];

  constructor(
    id: number,
    label: string,
    lineLimits: TerminalLineLimits | undefined,
    list: PreviewSourceList,
    entries: Output[] = [],
    isActive = true
  ) {
    this.id = id;
    this.label = label;
    this.lineLimits = lineLimits;
    this.#list = list;
    this.entries.push(...entries);
    this.isActive = isActive;
  }

  show(entries: Output[]): void {
    for (const entry of entries) {
      if (entry instanceof Output.Clear) {
        this.entries.length = 0;
        this.#storedEntries.length = 0;
      } else {
        this.#storedEntries.push(entry);
      }

      this.entries.push(entry);
    }

    if (this.entries.length > PreviewSource.MAX_ENTRIES) {
      this.entries.splice(0, this.entries.length - PreviewSource.MAX_ENTRIES);
    }

    if (this.#storedEntries.length > PreviewSource.MAX_STORED_ENTRIES) {
      this.#storedEntries.splice(0, this.#storedEntries.length - PreviewSource.MAX_STORED_ENTRIES);
    }

    this.#list.observer.handleEntries(this, entries);
  }

  store(): JobOutput {
    const writer = new BinaryWriter();

    writer.writeU32(this.#storedEntries.length);
    for (const entry of this.#storedEntries) entry.write(writer);

    return {
      label: this.label,
      lineLimits: this.lineLimits,
      data: Array.from(writer.getBytes())
    };
  }

  static readOutput(output: JobOutput): Output[] {
    const reader = new BinaryReader(Uint8Array.from(output.data));
    const count = reader.readU32();
    const entries: Output[] = [];

    for (let index = 0; index < count; index++) entries.push(Output.read(reader));
    reader.verifyEnd();

    return entries;
  }

  end(): void {
    this.isActive = false;
    this.#list.removeEndedSources();
  }
}

export class PreviewSourceList {
  static readonly MAX_SOURCES = 8;

  readonly observer: SourceListObserver;
  readonly #sources: PreviewSource[] = [];
  #currentSource: PreviewSource | null = null;
  #nextId: number;

  constructor(observer: SourceListObserver, firstId = 1) {
    this.observer = observer;
    this.#nextId = firstId;
  }

  get sources(): readonly PreviewSource[] {
    return this.#sources;
  }

  get currentSource(): PreviewSource | null {
    return this.#currentSource;
  }

  create(name: string, lineLimits: TerminalLineLimits | undefined): PreviewSource {
    const sameNameSources = this.#sources.filter(
      (source) => source.label === name || source.label.startsWith(`${name} #`)
    );
    const label = sameNameSources.some((source) => source.isActive) ? `${name} #${sameNameSources.length + 1}` : name;
    const source = new PreviewSource(this.#nextId++, label, lineLimits, this);

    this.#sources.push(source);
    this.#currentSource = source;
    this.removeEndedSources();

    return source;
  }

  restore(id: number, output: JobOutput): PreviewSource {
    const source = new PreviewSource(
      id,
      output.label,
      output.lineLimits,
      this,
      PreviewSource.readOutput(output),
      false
    );

    this.#nextId = Math.max(this.#nextId, id + 1);
    this.#sources.push(source);
    this.#currentSource = source;
    this.removeEndedSources();

    return source;
  }

  select(id: number): boolean {
    const source = this.#sources.find((candidate) => candidate.id === id);

    if (source === undefined || source === this.#currentSource) return false;
    this.#currentSource = source;
    this.observer.handleChange();

    return true;
  }

  removeEndedSources(): void {
    for (let index = 0; this.#sources.length > PreviewSourceList.MAX_SOURCES && index < this.#sources.length;) {
      const source = this.#sources[index]!;

      if (source.isActive || source === this.#currentSource) index++;
      else this.#sources.splice(index, 1);
    }

    this.observer.handleChange();
  }
}
