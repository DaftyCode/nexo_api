import { signal } from '@angular/core';
import type { ExportRequest } from '../../application/workspace-use-cases';
import { ExportItem } from '../../domain/export-choice';
import { WorkspaceDocument } from '../../domain/models';
import { SessionStore } from './session-store';
import { StateContext, Toast, success } from './state-context';

/** The export the dialog shows: what is exported and what may go with it. */
export interface ExportChoice {
  readonly request: ExportRequest;
  readonly items: readonly ExportItem[];
}

/** The password an import asks for, until the person answers; `wrong` after a wrong one. */
export interface PasswordAsk {
  readonly wrong: boolean;
  readonly answer: (password: string | undefined) => void;
}

const downloaded = (name: string): Toast =>
  success('File downloaded', 'toast.downloaded', { v0: name });

/**
 * Exports with the values and secrets the person chooses (C-03), and the password of the
 * secrets an import brings sealed: the export goes at once when nothing may go with it, and
 * through its dialog when something may.
 */
export class ExportStore {
  /** The export waiting in its dialog. */
  readonly choice = signal<ExportChoice | undefined>(undefined);
  /** The password an import is waiting for. */
  readonly asking = signal<PasswordAsk | undefined>(undefined);

  constructor(
    private readonly context: StateContext,
    private readonly session: SessionStore,
  ) {
    context.cases.imports.passwords.askWith((wrong) => this.ask(wrong));
  }

  /** Exports a document or, without one, the whole workspace. */
  open(document?: WorkspaceDocument) {
    const exports = this.context.cases.exports;
    const workspace = this.context.workspaceId();
    const name = this.session.workspaces().find((w) => w.id === workspace)?.name ?? '';
    return this.context.status.announce('The file could not be downloaded', async () => {
      const request = document
        ? { workspace, documents: [document.id] }
        : await exports.workspace(workspace, name);
      const items = await exports.plan(request);
      if (!items.length) return downloaded(await exports.download(request, []));
      this.choice.set({ request, items });
      return undefined;
    });
  }
  /** Downloads the export of the dialog with what the person ticked; closes it when done. */
  async download(include: readonly string[], password: string) {
    const choice = this.choice();
    if (!choice) return false;
    const exports = this.context.cases.exports;
    const done = await this.context.status.announce('The file could not be downloaded', async () =>
      downloaded(await exports.download(choice.request, include, password)),
    );
    if (done) this.choice.set(undefined);
    return done;
  }
  close() {
    this.choice.set(undefined);
  }

  private ask(wrong: boolean) {
    return new Promise<string | undefined>((resolve) =>
      this.asking.set({
        wrong,
        answer: (password) => {
          this.asking.set(undefined);
          resolve(password);
        },
      }),
    );
  }
}
