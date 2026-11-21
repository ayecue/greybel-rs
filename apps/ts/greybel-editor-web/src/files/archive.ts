import { strToU8, zipSync, type Zippable } from 'fflate';

/** A ZIP file built in the page and saved through the browser's download. */
export class Archive {
  readonly #files: Zippable = {};

  /** Adds `text` as UTF-8 at `path`, relative to the archive's root. */
  add(path: string, text: string): this {
    this.#files[path] = strToU8(text);

    return this;
  }

  get size(): number {
    return Object.keys(this.#files).length;
  }

  toBlob(): Blob {
    return new Blob([zipSync(this.#files, { level: 6 })], { type: 'application/zip' });
  }

  /** Saves the archive as `name` in the browser's download folder. */
  download(name: string): void {
    const url = URL.createObjectURL(this.toBlob());
    const link = document.createElement('a');

    link.href = url;
    link.download = name;
    link.click();
    setTimeout(() => URL.revokeObjectURL(url), 0);
  }
}
