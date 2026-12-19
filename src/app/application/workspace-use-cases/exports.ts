import { ApiPort, FilePort } from '../ports';
import { ExportItem, readExportItems } from '../../domain/export-choice';
import { WorkspaceDocument } from '../../domain/models';
import { fileName, workspaceArchive } from '../../domain/workspace-archive';
import { zipArchive } from '../../domain/zip';

/** The kinds of document an export takes. */
const EXPORTED = ['collection', 'environment', 'globals'];

/** What is exported: some documents, or a whole workspace named `archive`. */
export interface ExportRequest {
  readonly workspace: string;
  readonly documents: readonly string[];
  /** The name of the workspace, when the whole of it is exported as one ZIP. */
  readonly archive?: string;
}

/**
 * Exports of documents and of a whole workspace (C-03): what may go with them is listed
 * first, never a value; then only what the person ticked leaves, the secrets sealed with
 * the password they wrote, and the rest goes with its name and an empty value.
 */
export class ExportCases {
  constructor(
    private readonly api: ApiPort,
    private readonly files: FilePort,
  ) {}

  /** The export of a whole workspace: its collections, environments and globals. */
  async workspace(workspace: string, name: string): Promise<ExportRequest> {
    const listed = await this.api.documents(workspace);
    const documents = listed.filter((document) => EXPORTED.includes(document.kind));
    if (!documents.length) throw new Error('This workspace has no collections or environments');
    return { workspace, documents: documents.map((document) => document.id), archive: name };
  }
  /** The values and secrets the export may carry, without any value. */
  async plan(request: ExportRequest): Promise<ExportItem[]> {
    const plan = await this.api.execute<{ items?: unknown }>('export.plan', {
      workspace: request.workspace,
      documents: [...request.documents],
    });
    return readExportItems(plan.items);
  }
  /**
   * Downloads the export with the items of `include`, the secrets among them sealed with
   * `password`: one document as JSON, a workspace as a ZIP; returns the name of the file.
   */
  async download(request: ExportRequest, include: readonly string[], password = '') {
    const built = await this.api.execute<{ documents?: WorkspaceDocument[] }>('export.build', {
      workspace: request.workspace,
      documents: [...request.documents],
      include: [...include],
      ...(password ? { password } : {}),
    });
    const documents = built.documents ?? [];
    if (request.archive === undefined && documents.length === 1) {
      const [document] = documents;
      const kind = document.kind === 'environment' ? 'environment' : 'collection';
      const name = `${document.name.replace(/[^\w .-]/g, '_')}.${kind}.json`;
      this.files.download(name, JSON.stringify(document.value, null, 2));
      return name;
    }
    const name = `${fileName(request.archive ?? 'Nexo')}.zip`;
    const archive = zipArchive(workspaceArchive(documents));
    this.files.download(name, new Blob([archive], { type: 'application/zip' }));
    return name;
  }
}
