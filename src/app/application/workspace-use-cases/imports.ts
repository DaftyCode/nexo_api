import { ApiPort, FilePort } from '../ports';
import {
  BRUNO_MAX_FILES,
  brunoFile,
  brunoFolder,
  readImportReport,
} from '../../domain/import-report';
import { WorkspaceDocument } from '../../domain/models';
import { toVariableRows } from '../../domain/variables';
import { ARCHIVE_MAX, fileName, workspaceArchive } from '../../domain/workspace-archive';
import { zipArchive } from '../../domain/zip';
import { createDocument } from './types';
import { VariableCases } from './variables';

/** A file of a Bruno collection folder, as the engine reads it. */
export interface ImportedFile {
  path: string;
  content: string;
}
interface Imported {
  kind: string;
  name: string;
  value: unknown;
}
interface ImportResult extends Imported {
  more?: Imported[];
  report?: unknown;
}
/** What is imported: pasted content, the files of a Bruno folder or a ZIP in base64. */
export interface ImportInput {
  content?: string;
  files?: readonly ImportedFile[];
  archive?: string;
}

/**
 * Imports and exports: what other tools and Nexo export, a Bruno collection folder, a ZIP
 * of documents and the export of a whole workspace.
 */
export class ImportCases {
  constructor(
    private readonly api: ApiPort,
    private readonly files: FilePort,
    private readonly variables: VariableCases,
  ) {}

  /**
   * Imports a collection, environment or definition, the export of another API client
   * with the environments that came with it, or every document of a ZIP; returns the first
   * document and, when the engine gives one, the report of what came and what did not.
   */
  async import(workspace: string, input: ImportInput) {
    const result = await this.api.execute<ImportResult>('import', {
      content: input.content ?? '',
      ...(input.files ? { files: input.files } : {}),
      ...(input.archive ? { archive: input.archive } : {}),
    });
    const document = await this.place(workspace, result);
    for (const more of result.more ?? []) await this.place(workspace, more);
    return { document, report: readImportReport(result.report) };
  }
  /**
   * Imported globals join the workspace's, whose variables with the same key they replace;
   * every other document is created.
   */
  private async place(workspace: string, imported: Imported): Promise<WorkspaceDocument> {
    if (imported.kind !== 'globals')
      return createDocument(
        this.api,
        this.files.id(),
        workspace,
        imported.kind,
        imported.name,
        imported.value,
      );
    const rows = toVariableRows((imported.value as { values?: unknown } | null)?.values);
    const listed = (await this.api.documents(workspace)).find((d) => d.kind === 'globals');
    const existing = listed && (await this.loaded(listed));
    const kept = toVariableRows((existing?.value as { values?: unknown } | undefined)?.values);
    const keys = new Set(rows.map((row) => row.key));
    return this.variables.saveGlobals(workspace, existing, [
      ...kept.filter((row) => !keys.has(row.key)),
      ...rows,
    ]);
  }
  /**
   * Imports a Bruno collection, in `.bru` files or YAML, or one of its folders, from the
   * files of the folder chosen in the browser.
   */
  async folder(workspace: string, files: readonly File[]) {
    const path = (file: File) => file.webkitRelativePath || file.name;
    const chosen = files.filter((file) => brunoFile(path(file), file.size));
    if (!brunoFolder(chosen.map(path)))
      throw new Error(
        'Choose the folder of a Bruno collection (the one with bruno.json or opencollection.yml) or one of its folders',
      );
    if (chosen.length > BRUNO_MAX_FILES)
      throw new Error('A Bruno collection can have at most 5000 files');
    const read = await Promise.all(
      chosen.map(async (file) => ({ path: path(file), content: await this.files.read(file) })),
    );
    return this.import(workspace, { files: read });
  }
  /** Imports every document of a ZIP file, such as the export of a workspace. */
  async archive(workspace: string, file: File) {
    if (file.size > ARCHIVE_MAX) throw new Error('A ZIP file can have at most 32 MB');
    return this.import(workspace, { archive: await this.files.readBase64(file) });
  }
  /** A document with its value, for entries the listing returns without one. */
  private loaded(document: WorkspaceDocument) {
    return document.value === null || document.value === undefined
      ? this.api.document(document.id)
      : Promise.resolve(document);
  }
  /** Downloads a collection or environment as JSON; returns the name of the file. */
  export(document: WorkspaceDocument) {
    const name = `${document.name.replace(/[^\w .-]/g, '_')}.${document.kind === 'environment' ? 'environment' : 'collection'}.json`;
    this.files.download(name, JSON.stringify(document.value, null, 2));
    return name;
  }
  /**
   * Downloads every collection and environment of a workspace, and its globals, as one ZIP
   * named after it; returns the name of the file.
   */
  async exportWorkspace(workspace: string, name: string) {
    const listed = (await this.api.documents(workspace)).filter((document) =>
      ['collection', 'environment', 'globals'].includes(document.kind),
    );
    const files = workspaceArchive(await Promise.all(listed.map((d) => this.loaded(d))));
    if (!files.length) throw new Error('This workspace has no collections or environments');
    const file = `${fileName(name)}.zip`;
    this.files.download(file, new Blob([zipArchive(files)], { type: 'application/zip' }));
    return file;
  }
}
