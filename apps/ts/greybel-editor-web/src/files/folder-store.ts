const DATABASE = 'greybel-editor';
const STORE = 'folders';
const KEY = 'current';

/** A file's state on disk at the last read or save: its modification time (`File.lastModified`) and the hash of its text. */
export interface FileStamp {
  readonly modificationTime: number;
  readonly hash: string;
}

/** The local folder of the project and the project's files, which local storage may not fit. */
export interface FolderRecord {
  readonly handle: FileSystemDirectoryHandle;
  readonly stamps: ReadonlyMap<string, FileStamp>;
  readonly entry: string;
  readonly files: ReadonlyMap<string, string>;
}

/** Stores the open local folder in IndexedDB, which can store directory handles, so a reload reopens it. */
export class FolderStore {
  #database: Promise<IDBDatabase> | undefined;

  async load(): Promise<FolderRecord | undefined> {
    const record = await this.#request<FolderRecord | undefined>('readonly', (store) => store.get(KEY));

    return record?.handle === undefined ? undefined : record;
  }

  async put(record: FolderRecord): Promise<void> {
    await this.#request('readwrite', (store) => store.put(record, KEY));
  }

  async clear(): Promise<void> {
    await this.#request('readwrite', (store) => store.delete(KEY));
  }

  async #request<T>(mode: IDBTransactionMode, start: (store: IDBObjectStore) => IDBRequest): Promise<T> {
    const database = await this.#open();

    return new Promise<T>((resolve, reject) => {
      const request = start(database.transaction(STORE, mode).objectStore(STORE));

      request.onsuccess = () => resolve(request.result as T);
      request.onerror = () => reject(request.error ?? new Error('IndexedDB request failed'));
    });
  }

  #open(): Promise<IDBDatabase> {
    this.#database ??= new Promise((resolve, reject) => {
      const request = indexedDB.open(DATABASE, 1);

      request.onupgradeneeded = () => request.result.createObjectStore(STORE);
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error ?? new Error("IndexedDB didn't open"));
    });

    return this.#database;
  }
}
