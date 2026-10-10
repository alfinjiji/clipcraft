import { sameAssetMetadata } from './asset-identity';
import { parseProject, serializeProject } from '@clipcraft/project-schema';
import type { Project, Asset } from '@clipcraft/project-schema';
export class StorageFailure extends Error {
  constructor(
    public readonly kind: 'conflict' | 'invalid' | 'unavailable' | 'quota' | 'missing',
    message: string,
  ) {
    super(message);
    this.name = 'StorageFailure';
  }
}
interface RecordSnapshot {
  id: string;
  name: string;
  revision: number;
  updatedAt: string;
  current: string;
  previous: string | null;
}
interface Binding {
  id: string;
  asset: Asset;
  path: string | null;
  blob: Blob | null;
}
export interface ProjectSummary {
  id: string;
  name: string;
  revision: number;
  updatedAt: string;
}
export interface LoadedProject {
  project: Project;
  storedRevision: number;
  recovered: boolean;
  warning: string | null;
}
const bindingKey = (asset: Asset) => `${asset.id}:${asset.hash}`;
const request = <T>(req: IDBRequest<T>) =>
  new Promise<T>((resolve, reject) => {
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
const complete = (tx: IDBTransaction) => {
  const done = new Promise<void>((resolve, reject) => {
    tx.oncomplete = () => resolve();
    tx.onabort = () => reject(tx.error ?? new Error('Storage transaction aborted.'));
    tx.onerror = () => {};
  });
  void done.catch(() => {}); // request rejection can precede transaction abort
  return done;
};
export class LocalRepository {
  private db: Promise<IDBDatabase> | null = null;
  constructor(private readonly databaseName = 'clipcraft-v1') {}
  private open() {
    if (!this.db)
      this.db = new Promise<IDBDatabase>((resolve, reject) => {
        if (typeof indexedDB === 'undefined') {
          reject(
            new StorageFailure(
              'unavailable',
              'IndexedDB is unavailable. Download a manifest backup.',
            ),
          );
          return;
        }
        const r = indexedDB.open(this.databaseName, 1);
        r.onupgradeneeded = () => {
          r.result.createObjectStore('projects', { keyPath: 'id' });
          r.result.createObjectStore('bindings', { keyPath: 'id' });
        };
        r.onsuccess = () => {
          r.result.onversionchange = () => r.result.close();
          resolve(r.result);
        };
        r.onerror = () => reject(r.error);
        r.onblocked = () =>
          reject(
            new StorageFailure(
              'unavailable',
              'Storage upgrade blocked. Close other ClipCraft tabs.',
            ),
          );
      });
    return this.db;
  }
  async list(): Promise<ProjectSummary[]> {
    const db = await this.open();
    const tx = db.transaction('projects', 'readonly');
    const done = complete(tx);
    const rows = (await request(tx.objectStore('projects').getAll())) as RecordSnapshot[];
    await done;
    return rows
      .filter((row) => typeof row.id === 'string' && row.id.length <= 128)
      .map(({ id, name, revision, updatedAt }) => ({
        id,
        name: typeof name === 'string' ? name.slice(0, 1024) : 'Invalid stored project',
        revision: Number.isSafeInteger(revision) ? revision : 0,
        updatedAt: typeof updatedAt === 'string' ? updatedAt : '',
      }))
      .sort((a, b) => b.updatedAt.localeCompare(a.updatedAt));
  }
  async load(id: string, allowRecovery = false): Promise<LoadedProject> {
    const db = await this.open();
    const tx = db.transaction('projects', 'readonly');
    const done = complete(tx);
    const row = (await request(tx.objectStore('projects').get(id))) as RecordSnapshot | undefined;
    await done;
    if (!row) throw new StorageFailure('missing', 'Project is no longer stored.');
    if (!Number.isSafeInteger(row.revision) || row.revision < 0)
      throw new StorageFailure(
        'invalid',
        'Stored revision pointer is invalid. Restore a manifest backup.',
      );
    try {
      return {
        project: (() => {
          const p = parseProject(row.current);
          if (p.id !== id || p.revision !== row.revision)
            throw new Error('Snapshot pointer mismatch.');
          return p;
        })(),
        storedRevision: row.revision,
        recovered: false,
        warning: null,
      };
    } catch (error) {
      if (!allowRecovery)
        throw new StorageFailure(
          'invalid',
          `Current snapshot is invalid. Use Recover prior snapshot. ${String(error)}`,
        );
      if (!row.previous)
        throw new StorageFailure(
          'invalid',
          'There is no prior snapshot to recover. Download/restore your backup.',
        );
      const previous = parseProject(row.previous);
      if (previous.id !== id || previous.revision >= row.revision)
        throw new StorageFailure(
          'invalid',
          'Prior snapshot pointer is invalid. Restore a manifest backup.',
        );
      return {
        project: { ...previous, revision: row.revision + 1 },
        storedRevision: row.revision,
        recovered: true,
        warning:
          'Recovered prior snapshot. Corrupt bytes are preserved until the recovered revision is successfully saved.',
      };
    }
  }
  async save(project: Project, expectedRevision: number | null): Promise<void> {
    const text = serializeProject(project);
    const run = async () => {
      const db = await this.open();
      const tx = db.transaction('projects', 'readwrite');
      const done = complete(tx);
      const store = tx.objectStore('projects');
      const row = (await request(store.get(project.id))) as RecordSnapshot | undefined;
      if ((row?.revision ?? null) !== expectedRevision) {
        tx.abort();
        await done.catch(() => {});
        throw new StorageFailure(
          'conflict',
          'Another tab changed this project. Download your manifest, then reopen the stored project.',
        );
      }
      if (row && project.revision <= row.revision) {
        tx.abort();
        await done.catch(() => {});
        throw new StorageFailure('conflict', 'Save revision is stale.');
      }
      let previous = row?.previous ?? null;
      if (row)
        try {
          parseProject(row.current);
          previous = row.current;
        } catch {
          /* retain known-good prior, not corrupt current */
        }
      store.put({
        id: project.id,
        name: project.name,
        revision: project.revision,
        updatedAt: project.updatedAt,
        current: text,
        previous,
      } satisfies RecordSnapshot);
      await done;
    };
    try {
      if (typeof navigator !== 'undefined' && navigator.locks)
        await navigator.locks.request(`clipcraft-save-${project.id}`, run);
      else await run();
    } catch (error) {
      if (error instanceof StorageFailure) throw error;
      throw new StorageFailure(
        error instanceof DOMException && error.name === 'QuotaExceededError'
          ? 'quota'
          : 'unavailable',
        `Save failed: ${error instanceof Error ? error.message : String(error)}. Download a manifest backup.`,
      );
    }
  }
  async storeAsset(
    asset: Asset,
    blob: Blob,
    verifyHash: (blob: Blob) => Promise<string>,
  ): Promise<void> {
    if (blob.size !== asset.byteLength || blob.size > 10 * 1024 * 1024)
      throw new Error('Asset byte length/budget mismatch.');
    let path: string | null = null;
    let storedBlob: Blob | null = blob;
    let verificationBlob = blob;
    if (typeof navigator !== 'undefined' && navigator.storage?.getDirectory) {
      const root = await navigator.storage.getDirectory();
      const dir = await root.getDirectoryHandle('clipcraft-assets', { create: true });
      path = crypto.randomUUID();
      const handle = await dir.getFileHandle(path, { create: true });
      const writer = await handle.createWritable();
      try {
        await writer.write(blob);
        await writer.close();
        verificationBlob = await handle.getFile();
        if (verificationBlob.size !== blob.size) throw new Error('Stored asset length mismatch.');
        storedBlob = null;
      } catch (error) {
        await writer.abort().catch(() => {});
        throw error;
      }
    }
    if ((await verifyHash(verificationBlob)) !== asset.hash)
      throw new Error('Stored asset hash verification failed. Binding was not committed.');
    const db = await this.open();
    const tx = db.transaction('bindings', 'readwrite');
    const done = complete(tx);
    tx.objectStore('bindings').put({
      id: bindingKey(asset),
      asset,
      path,
      blob: storedBlob,
    } satisfies Binding);
    await done;
  }
  async resolveAsset(asset: Asset): Promise<Blob | null> {
    const db = await this.open();
    const tx = db.transaction('bindings', 'readonly');
    const done = complete(tx);
    const binding = (await request(tx.objectStore('bindings').get(bindingKey(asset)))) as
      Binding | undefined;
    await done;
    if (!binding?.asset || binding.asset.hash !== asset.hash) return null;
    if (!sameAssetMetadata(binding.asset, asset)) return null;
    try {
      let blob = binding.blob;
      if (binding.path) {
        const root = await navigator.storage.getDirectory();
        const dir = await root.getDirectoryHandle('clipcraft-assets');
        blob = await (await dir.getFileHandle(binding.path)).getFile();
      }
      return blob?.size === asset.byteLength ? blob : null;
    } catch {
      return null;
    }
  }
  async missing(project: Project): Promise<string[]> {
    const missing: string[] = [];
    for (const a of project.assets) if (!(await this.resolveAsset(a))) missing.push(a.id);
    return missing;
  }
  close() {
    void this.db?.then((db) => db.close()).catch(() => {});
    this.db = null;
  }
}
export interface SavePort {
  save(project: Project, expectedRevision: number | null): Promise<void>;
}
/** One active write and one newest pending revision. Errors stop automatic retry. */
export class Autosaver {
  private pending: Project | null = null;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private flight: Promise<void> | null = null;
  private stopped = false;
  constructor(
    private readonly repository: SavePort,
    private expectedRevision: number | null,
    private readonly onSaved: (revision: number) => void,
    private readonly onError: (error: unknown) => void,
    private readonly delay = 500,
    private readonly onStarted: () => void = () => {},
  ) {}
  queue(project: Project) {
    this.pending = project;
    clearTimeout(this.timer);
    if (!this.stopped)
      this.timer = setTimeout(() => {
        void this.flush();
      }, this.delay);
  }
  async flush(): Promise<void> {
    clearTimeout(this.timer);
    this.stopped = false;
    if (this.flight) {
      await this.flight;
      if (this.pending && !this.stopped) return this.flush();
      return;
    }
    if (!this.pending) return;
    this.flight = this.run();
    await this.flight;
    this.flight = null;
  }
  private async run() {
    while (this.pending && !this.stopped) {
      const p = this.pending;
      this.pending = null;
      try {
        this.onStarted();
        await this.repository.save(p, this.expectedRevision);
        this.expectedRevision = p.revision;
        this.onSaved(p.revision);
      } catch (error) {
        this.pending = this.pending ?? p;
        this.stopped = true;
        this.onError(error);
      }
    }
  }
  discard() {
    clearTimeout(this.timer);
    this.pending = null;
    this.stopped = true;
  }
}
