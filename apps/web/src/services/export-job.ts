import { recoverExportStages, removeExport } from '@clipcraft/media-engine';
import type { ExportProfile } from '@clipcraft/media-engine';
import type { Project } from '@clipcraft/project-schema';
import type { ExportProgress } from '@clipcraft/rendering';
import type { ExportReply } from './export.worker';
export type CompletedExport = Extract<ExportReply, { kind: 'complete' }>;
/** One worker and one locked OPFS stage; original project/media storage is never written. */
export class ExportJob {
  private worker: Worker | null = null;
  private reject: ((error: Error) => void) | null = null;
  private timer: ReturnType<typeof setTimeout> | null = null;
  private id: string | null = null;
  private epoch = 0;
  private ended: Promise<void> = Promise.resolve();
  private endWorker: (() => void) | null = null;
  private releasing: Promise<void> | null = null;
  private unlock: (() => void) | null = null;
  async recover() {
    await recoverExportStages();
  }
  private stopWorker() {
    this.worker?.terminate();
    this.worker = null;
    this.endWorker?.();
    this.endWorker = null;
    if (this.timer) clearTimeout(this.timer);
    this.timer = null;
  }
  private request(
    id: string,
    message: object,
    progress?: (value: ExportProgress) => void,
  ): Promise<ExportReply> {
    if (this.worker) throw new Error('Another export operation is active.');
    return new Promise((resolve, reject) => {
      const worker = new Worker(new URL('./export.worker.ts', import.meta.url), { type: 'module' });
      this.worker = worker;
      this.ended = new Promise<void>((resolve) => {
        this.endWorker = resolve;
      });
      this.reject = reject;
      const fail = (message: string) => {
        this.stopWorker();
        this.reject = null;
        reject(new Error(message));
      };
      const arm = () => {
        if (this.timer) clearTimeout(this.timer);
        this.timer = setTimeout(
          () => fail('Export worker stopped responding. Temporary output will be removed; retry.'),
          60000,
        );
      };
      worker.onerror = () =>
        fail('Export worker failed. Retry after checking local storage and codec availability.');
      worker.onmessageerror = () => fail('Export worker returned an invalid response.');
      worker.onmessage = ({ data: reply }: MessageEvent<ExportReply>) => {
        if (reply?.version !== 1 || reply.id !== id) return;
        if (reply.kind === 'pong') return;
        arm();
        if (reply.kind === 'progress') {
          progress?.(reply.progress);
          return;
        }
        this.stopWorker();
        this.reject = null;
        if (reply.kind === 'error') reject(new Error(reply.message));
        else resolve(reply);
      };
      arm();
      try {
        worker.postMessage({ version: 1, id, ...message });
      } catch (error) {
        fail(error instanceof Error ? error.message : 'Cannot start export worker.');
      }
    });
  }
  async probe(profile: ExportProfile, withAudio: boolean) {
    const reply = await this.request(crypto.randomUUID(), { kind: 'probe', profile, withAudio });
    if (reply.kind !== 'probe') throw new Error('Unexpected encoder probe result.');
    return reply;
  }
  async start(
    project: Project,
    profile: ExportProfile,
    progress: (value: ExportProgress) => void,
  ): Promise<CompletedExport> {
    await this.release();
    const epoch = this.epoch;
    if (!navigator.locks || !navigator.storage?.getDirectory)
      throw new Error('Export requires local OPFS storage and Web Locks in this browser.');
    const id = crypto.randomUUID();
    this.id = id;
    await new Promise<void>((resolve, reject) => {
      const held = new Promise<void>((done) => {
        this.unlock = done;
      });
      void navigator.locks
        .request(`clipcraft-export:${id}`, async () => {
          resolve();
          await held;
        })
        .catch(reject);
    });
    try {
      if (epoch !== this.epoch) throw new Error('Export cancelled.');
      const reply = await this.request(
        id,
        { kind: 'export', project: structuredClone(project), profile },
        progress,
      );
      if (reply.kind !== 'complete') throw new Error('Unexpected export result.');
      return reply;
    } catch (error) {
      await this.release();
      throw error;
    }
  }
  release(): Promise<void> {
    if (this.releasing) return this.releasing;
    this.epoch++;
    const id = this.id;
    this.releasing = (async () => {
      try {
        if (id && this.worker) {
          this.worker.postMessage({ version: 1, id, kind: 'cancel' });
          let timer: ReturnType<typeof setTimeout> | undefined;
          try {
            await Promise.race([
              this.ended,
              new Promise<never>((_, reject) => {
                timer = setTimeout(
                  () =>
                    reject(
                      new Error(
                        'Export cancellation timed out; reopen Export to recover temporary storage.',
                      ),
                    ),
                  10000,
                );
              }),
            ]);
          } finally {
            if (timer) clearTimeout(timer);
            this.stopWorker();
          }
        } else this.stopWorker();
        if (id) await removeExport(id);
      } finally {
        this.stopWorker();
        this.reject?.(new Error('Export cancelled.'));
        this.reject = null;
        this.id = null;
        this.unlock?.();
        this.unlock = null;
      }
    })().finally(() => {
      this.releasing = null;
    });
    return this.releasing;
  }
}
