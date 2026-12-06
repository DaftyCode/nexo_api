import { TranslocoPipe } from '@jsverse/transloco';
import { Component, ChangeDetectionStrategy, inject, signal } from '@angular/core';
import { FormField, form, min, max } from '@angular/forms/signals';

import { WorkspaceState } from './workspace-state';
import { DATA } from '../composition/providers';
import { RunnerStore } from './runner-store';
import { blockedSecret } from '../domain/secrets';
import { CodeEditor } from './code-editor';
import { CompareStore } from './compare/compare-store';
import { TableExport } from './table-export';
import { TableExportOptions } from '../application/workspace-use-cases/table-export';
import { runReport } from '../domain/reports';
import { MessagePipe } from './message-pipe';

@Component({
  imports: [MessagePipe, TranslocoPipe, FormField, CodeEditor, TableExport],
  changeDetection: ChangeDetectionStrategy.OnPush,
  selector: 'app-runner-panel',
  styleUrl: './runner-panel.scss',
  templateUrl: './runner-panel.html',
})
export class RunnerPanel {
  protected readonly state = inject(WorkspaceState);
  private readonly data = inject(DATA);
  protected readonly runner = inject(RunnerStore);
  /** Compares two responses of the last run. */
  protected readonly comparing = inject(CompareStore);
  /** Starting, polling and cancelling runs report their errors in this panel. */
  protected readonly task = this.runner.task;
  protected readonly blocked = blockedSecret;
  protected readonly model = signal({ collection: '', iterations: 1, delay: 0, data: '[]' });
  protected readonly fields = form(this.model, (p) => {
    min(p.iterations, 1);
    max(p.iterations, 10000);
    min(p.delay, 0);
    max(p.delay, 60000);
  });
  /** A printable report of the run shown. */
  protected exportPdf() {
    const run = this.runner.run();
    if (run) this.state.report.set(this.state.reports.runReport(run, this.runner.collectionName()));
  }
  /** The run shown as a CSV or Excel file: one row per request and iteration. */
  protected readonly exportTable = async (options: TableExportOptions) => {
    const run = this.runner.run();
    if (!run) throw new Error('Run a collection first');
    return this.state.cases.tables.run(
      this.state.workspaceId(),
      runReport(run, this.runner.collectionName()),
      options,
    );
  };
  protected start() {
    void this.task.run(async () => {
      const m = this.model();
      let data: unknown;
      try {
        data = JSON.parse(m.data || '[]');
      } catch {
        throw new Error('Iteration data must be a JSON array');
      }
      if (!Array.isArray(data)) throw new Error('Iteration data must be a JSON array');
      await this.runner.start(
        m.collection || this.state.collections()[0]?.id,
        m.iterations,
        data,
        Math.min(Math.max(Number(m.delay) || 0, 0), 60000),
      );
    });
  }
  protected async file(event: Event) {
    const file = (event.target as HTMLInputElement).files?.[0];
    if (!file) return;
    await this.task.run(async () => {
      const content = await file.text();
      // CSV and JSON files are parsed without storing a dataset.
      const rows = await this.data.parseRows(this.state.workspaceId(), content);
      this.model.update((m) => ({ ...m, data: JSON.stringify(rows, null, 2) }));
    });
  }
}
