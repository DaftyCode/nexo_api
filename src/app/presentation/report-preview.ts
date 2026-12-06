import { TranslocoPipe } from '@jsverse/transloco';
import { DatePipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, ElementRef, inject, viewChild } from '@angular/core';
import type { Report } from '../application/report-use-cases';
import { WorkspaceState } from './workspace-state';
import { MessagePipe } from './message-pipe';

/**
 * A report as it will be printed: a run, a request with its response, or the documentation
 * of a collection. "Print or save as PDF" opens the system dialog, where PDF is one of the
 * printers.
 */
@Component({
  imports: [MessagePipe, TranslocoPipe, DatePipe],
  changeDetection: ChangeDetectionStrategy.OnPush,
  selector: 'app-report-preview',
  styleUrl: './report-preview.scss',
  templateUrl: './report-preview.html',
})
export class ReportPreview {
  protected readonly state = inject(WorkspaceState);
  private readonly sheet = viewChild<ElementRef<HTMLElement>>('sheet');
  /** What each kind of report is, under its title. */
  protected readonly kinds: Record<Report['kind'], string> = {
    run: 'Collection run report',
    request: 'Request and response',
    collection: 'Collection documentation',
    diagram: 'Entity-relationship diagram',
  };

  protected async print() {
    const sheet = this.sheet()?.nativeElement;
    if (!sheet) return;
    try {
      await this.state.reports.print(sheet);
    } catch (error) {
      this.state.error.set(this.state.describe(error));
    }
  }
  protected close() {
    this.state.closeReport();
  }
  /** Indentation of a documentation entry by its depth in the folders. */
  protected indent(depth: number) {
    return `${Math.min(depth, 6) * 14}px`;
  }
}
