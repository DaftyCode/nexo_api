import { computed, signal } from '@angular/core';
import { WorkspaceDocument } from '../../domain/models';
import { GroupSettings } from '../../domain/collection-settings';
import { ordered } from '../../domain/ordering';
import { StateContext } from './state-context';

/** Documents of the current workspace, kept in sync with saves instead of full reloads. */
export class DocumentsStore {
  readonly documents = signal<WorkspaceDocument[]>([]);
  /** The session the workspace was opened with: its tabs and the order of its collections. */
  readonly session = signal<WorkspaceDocument | undefined>(undefined);
  /** Collection ids in the order the person dragged them to; new ones go before them. */
  readonly collectionOrder = signal<readonly string[]>([]);
  readonly collections = computed(() =>
    ordered(
      this.documents().filter((d) => d.kind === 'collection'),
      this.collectionOrder(),
    ),
  );
  readonly environments = computed(() => this.documents().filter((d) => d.kind === 'environment'));
  readonly history = computed(() => this.documents().filter((d) => d.kind === 'history'));
  readonly globalsDocument = computed(() => this.documents().find((d) => d.kind === 'globals'));

  constructor(private readonly context: StateContext) {}

  async refresh() {
    const all = await this.context.cases.documents(this.context.workspaceId());
    // The session is not a resource of the workspace: it says how to show the others. The
    // history of a monitor is read when the monitor is opened.
    this.session.set(all.find((d) => d.kind === 'session'));
    this.documents.set(all.filter((d) => d.kind !== 'session' && d.kind !== 'monitor-history'));
  }
  /** Replaces saved documents locally so the UI does not reload the whole workspace. */
  applySaved(saved: WorkspaceDocument[]) {
    if (!saved.length) return;
    this.documents.update((documents) => {
      const next = [...documents];
      for (const document of saved) {
        const index = next.findIndex((d) => d.id === document.id);
        if (index < 0) next.push(document);
        else next[index] = document;
      }
      return next;
    });
  }
  forget(document: WorkspaceDocument) {
    this.documents.update((documents) => documents.filter((d) => d.id !== document.id));
  }
  async remove(document: WorkspaceDocument) {
    await this.context.cases.removeDocument(document);
    this.forget(document);
  }
  async createCollection(name: string) {
    const created = await this.context.cases.createCollection(this.context.workspaceId(), name);
    this.applySaved([created]);
    return created;
  }
  /**
   * Imports a collection, environment or definition, the documents of a ZIP file or a Bruno
   * collection folder from its `files`; returns the first document created and the report
   * of the import.
   */
  async importContent(content: string, files?: readonly File[]) {
    const workspace = this.context.workspaceId();
    const imports = this.context.cases.imports;
    const archive = files?.length === 1 && /\.zip$/i.test(files[0].name) ? files[0] : undefined;
    const imported = archive
      ? await imports.archive(workspace, archive)
      : files
        ? await imports.folder(workspace, files)
        : await imports.import(workspace, { content });
    await this.refresh();
    return imported;
  }
  async saveCollectionSettings(
    id: string,
    settings: GroupSettings,
    folder: readonly number[] = [],
  ) {
    const document = this.collections().find((d) => d.id === id);
    if (!document) throw new Error('Choose a collection');
    this.applySaved([
      await this.context.cases.variables.saveCollectionSettings(document, settings, folder),
    ]);
  }
  /** Keeps the most recent history entries; older ones are removed in the background. */
  async pruneHistory(keep = 200) {
    const old = this.history()
      .slice()
      .sort((a, b) => b.updated_at - a.updated_at)
      .slice(keep);
    for (const document of old) {
      try {
        await this.remove(document);
      } catch {
        return;
      }
    }
  }
}
