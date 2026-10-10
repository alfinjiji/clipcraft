import { validateProject } from '@clipcraft/project-schema';
import type { Project } from '@clipcraft/project-schema';
import { applyCommand, documentPatch } from './timeline';
import type { Command, EditFailure, EditResult, DocumentPatch } from './timeline';
interface Entry {
  before: DocumentPatch;
  after: DocumentPatch;
  description: string;
  bytes: number;
}
function freeze<T>(value: T): T {
  if (value && typeof value === 'object' && !Object.isFrozen(value)) {
    Object.freeze(value);
    for (const v of Object.values(value)) freeze(v);
  }
  return value;
}
export class EditorSession {
  private currentProject: Project;
  get project() {
    return this.currentProject;
  }
  private undoEntries: Entry[] = [];
  private redoEntries: Entry[] = [];
  constructor(
    project: Project,
    private readonly limit = 100,
    private readonly byteBudget = 8 * 1024 * 1024,
  ) {
    this.currentProject = freeze(validateProject(project));
  }
  get canUndo() {
    return this.undoEntries.length > 0;
  }
  get canRedo() {
    return this.redoEntries.length > 0;
  }
  get historyLength() {
    return this.undoEntries.length;
  }
  execute(commands: Command | Command[], date: string): EditResult | EditFailure {
    const before = this.project;
    let current = before;
    const descriptions: string[] = [];
    for (const c of Array.isArray(commands) ? commands : [commands]) {
      const result = applyCommand(current, c, date);
      if (!result.ok) return result;
      current = result.project;
      descriptions.push(result.description);
    }
    if (current === before)
      return { ok: true, project: before, description: 'No change', inverse: {} };
    current = { ...current, revision: before.revision + 1, updatedAt: date };
    const entry: Entry = {
      before: documentPatch(current, before),
      after: documentPatch(before, current),
      description: descriptions.join(', '),
      bytes: 0,
    };
    entry.bytes = new TextEncoder().encode(JSON.stringify(entry)).length;
    this.undoEntries.push(entry);
    this.redoEntries = [];
    while (
      this.undoEntries.length > this.limit ||
      this.undoEntries.reduce((n, e) => n + e.bytes, 0) > this.byteBudget
    )
      this.undoEntries.shift();
    this.currentProject = freeze(current);
    return {
      ok: true,
      project: this.project,
      description: entry.description,
      inverse: entry.before,
    };
  }
  private restore(direction: 'undo' | 'redo', date: string): EditResult | EditFailure {
    const source = direction === 'undo' ? this.undoEntries : this.redoEntries;
    const entry = source.at(-1);
    if (!entry) return { ok: false, error: `Nothing to ${direction}.` };
    const next = {
      ...this.project,
      ...(direction === 'undo' ? entry.before : entry.after),
      revision: this.project.revision + 1,
      updatedAt: date,
    };
    try {
      validateProject(next);
    } catch (error) {
      return { ok: false, error: String(error) };
    }
    source.pop();
    (direction === 'undo' ? this.redoEntries : this.undoEntries).push(entry);
    this.currentProject = freeze(next);
    return {
      ok: true,
      project: this.project,
      description: direction,
      inverse: direction === 'undo' ? entry.after : entry.before,
    };
  }
  undo(date: string) {
    return this.restore('undo', date);
  }
  redo(date: string) {
    return this.restore('redo', date);
  }
}
