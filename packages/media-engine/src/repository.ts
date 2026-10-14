import { sameAssetMetadata } from './asset-identity';
import { parseProject, serializeProject } from '@clipcraft/project-schema';
import type { Project, Asset } from '@clipcraft/project-schema';
import { checkCancelled, checkFileSize, IMPORT_LIMITS } from './import-policy';
import type { ProgressCallback } from './import-policy';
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
interface StagedImport {
  id: string;
  path: string;
}
export interface StoreAssetOptions {
  signal?: AbortSignal;
  progress?: ProgressCallback;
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
  migrated: boolean;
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
        const r = indexedDB.open(this.databaseName, 2);
        r.onupgradeneeded = () => {
          for (const name of ['projects', 'bindings', 'staging'])
            if (!r.result.objectStoreNames.contains(name))
              r.result.createObjectStore(name, { keyPath: 'id' });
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
        migrated: JSON.parse(row.current).schemaVersion !== 3,
        warning:
          JSON.parse(row.current).schemaVersion !== 3
            ? 'Older project upgraded in memory. Save or edit writes version 3; older ClipCraft versions cannot open version 3. Original stored bytes stay unchanged until then.'
            : null,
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
        migrated: JSON.parse(row.previous).schemaVersion !== 3,
        warning:
          'Recovered prior snapshot. Corrupt bytes are preserved until the recovered revision is successfully saved.' +
          (JSON.parse(row.previous).schemaVersion !== 3
            ? ' Older project upgraded in memory; saving writes version 3, which older ClipCraft versions cannot open.'
            : ''),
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
    options: StoreAssetOptions = {},
  ): Promise<void> {
    checkFileSize(blob.size);
    checkCancelled(options.signal);
    if (blob.size !== asset.byteLength) throw new Error('Asset byte length/budget mismatch.');
    const opfs = typeof navigator !== 'undefined' && !!navigator.storage?.getDirectory;
    if (!opfs && blob.size > IMPORT_LIMITS.fallbackBytes)
      throw new StorageFailure(
        'unavailable',
        'Files above 10 MiB need OPFS storage in a qualified desktop browser. Enable site storage or use Chrome.',
      );
    if (typeof navigator !== 'undefined' && navigator.storage?.estimate) {
      const estimate = await navigator.storage.estimate();
      if (
        estimate.quota !== undefined &&
        estimate.usage !== undefined &&
        estimate.quota - estimate.usage < blob.size * 2 + 64 * 1024 ** 2
      )
        throw new StorageFailure(
          'quota',
          'Insufficient browser storage for this import and its temporary write. Free site/disk space and retry; back up originals first.',
        );
    }
    const stageId = crypto.randomUUID();
    const run = () => this.writeAsset(asset, blob, verifyHash, options, opfs, stageId);
    try {
      if (typeof navigator !== 'undefined' && navigator.locks)
        await navigator.locks.request(
          this.importLock(stageId),
          options.signal ? { signal: options.signal } : {},
          run,
        );
      else await run();
    } catch (error) {
      if (error instanceof DOMException && error.name === 'QuotaExceededError')
        throw new StorageFailure(
          'quota',
          'Browser storage quota or disk capacity was exhausted. The import was not committed. Free space and retry.',
        );
      throw error;
    }
  }
  private importLock(id: string) {
    return `clipcraft-import-${this.databaseName}-${id}`;
  }
  private async clearStage(stage: StagedImport) {
    const root = await navigator.storage.getDirectory();
    const dir = await root.getDirectoryHandle('clipcraft-assets', { create: true });
    try {
      await dir.removeEntry(stage.path);
    } catch (error) {
      if (!(error instanceof DOMException && error.name === 'NotFoundError')) throw error;
    }
    const db = await this.open(),
      tx = db.transaction('staging', 'readwrite'),
      done = complete(tx);
    tx.objectStore('staging').delete(stage.id);
    await done;
  }
  /** Only uncommitted stages are eligible; the same per-job lock protects other live tabs. */
  async recoverImports(): Promise<number> {
    if (typeof navigator === 'undefined' || !navigator.locks || !navigator.storage?.getDirectory)
      return 0;
    const db = await this.open(),
      tx = db.transaction(['staging', 'bindings'], 'readonly'),
      done = complete(tx);
    const stages = (await request(tx.objectStore('staging').getAll())) as StagedImport[];
    const bindings = (await request(tx.objectStore('bindings').getAll())) as Binding[];
    await done;
    let removed = 0;
    for (const stage of stages) {
      if (bindings.some((binding) => binding.path === stage.path)) continue;
      await navigator.locks.request(
        this.importLock(stage.id),
        { ifAvailable: true },
        async (lock) => {
          if (!lock) return;
          // A live job can finish between the initial journal read and lock acquisition.
          const check = db.transaction('staging', 'readonly'),
            checked = complete(check);
          const remaining = await request(check.objectStore('staging').get(stage.id));
          await checked;
          if (!remaining) return;
          await this.clearStage(stage);
          removed++;
        },
      );
    }
    return removed;
  }
  private async writeAsset(
    asset: Asset,
    blob: Blob,
    verifyHash: (blob: Blob) => Promise<string>,
    options: StoreAssetOptions,
    opfs: boolean,
    stageId: string,
  ) {
    const db = await this.open();
    let path: string | null = null;
    let storedBlob: Blob | null = blob;
    let verificationBlob = blob;
    let staged = false,
      committed = false;
    try {
      if (opfs) {
        path = stageId;
        const journal = db.transaction('staging', 'readwrite'),
          journalDone = complete(journal);
        journal.objectStore('staging').put({ id: stageId, path } satisfies StagedImport);
        await journalDone;
        staged = true;
        checkCancelled(options.signal);
        const root = await navigator.storage.getDirectory();
        const dir = await root.getDirectoryHandle('clipcraft-assets', { create: true });
        const handle = await dir.getFileHandle(path, { create: true });
        const writer = await handle.createWritable();
        const abortWriter = () => {
          void writer.abort().catch(() => {});
        };
        options.signal?.addEventListener('abort', abortWriter, { once: true });
        try {
          for (let offset = 0; offset < blob.size; offset += IMPORT_LIMITS.chunkBytes) {
            checkCancelled(options.signal);
            const end = Math.min(blob.size, offset + IMPORT_LIMITS.chunkBytes);
            await writer.write(blob.slice(offset, end));
            options.progress?.({ stage: 'writing', completedBytes: end, totalBytes: blob.size });
          }
          checkCancelled(options.signal);
          await writer.close();
          verificationBlob = await handle.getFile();
          if (verificationBlob.size !== blob.size) throw new Error('Stored asset length mismatch.');
          storedBlob = null;
        } catch (error) {
          await writer.abort().catch(() => {});
          checkCancelled(options.signal);
          throw error;
        } finally {
          options.signal?.removeEventListener('abort', abortWriter);
        }
      }
      if ((await verifyHash(verificationBlob)) !== asset.hash)
        throw new Error('Stored asset hash verification failed. Binding was not committed.');
      checkCancelled(options.signal);
      options.progress?.({ stage: 'committing', completedBytes: blob.size, totalBytes: blob.size });
      const tx = db.transaction(['bindings', 'staging'], 'readwrite');
      const done = complete(tx);
      tx.objectStore('bindings').put({
        id: bindingKey(asset),
        asset,
        path,
        blob: storedBlob,
      } satisfies Binding);
      if (staged) tx.objectStore('staging').delete(stageId);
      await done;
      committed = true;
    } catch (error) {
      if (staged && !committed && path)
        try {
          await this.clearStage({ id: stageId, path });
        } catch {
          throw new Error(
            `Import failed; staged bytes could not be removed. Restart ClipCraft to retry cleanup. ${error instanceof Error ? error.message : String(error)}`,
          );
        }
      throw error;
    }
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
