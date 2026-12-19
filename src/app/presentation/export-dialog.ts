import { TranslocoPipe } from '@jsverse/transloco';
import {
  ChangeDetectionStrategy,
  Component,
  computed,
  effect,
  inject,
  signal,
  untracked,
} from '@angular/core';
import { FormField, form } from '@angular/forms/signals';
import {
  EXPORT_GROUPS,
  ExportGroup,
  ExportItem,
  exportSections,
  groupState,
  passwordProblem,
  sealsSecrets,
  withGroup,
  withItem,
} from '../domain/export-choice';
import { WorkspaceState } from './workspace-state';

/** The words of each group's box and of each kind of item. */
const GROUPS: Record<ExportGroup, string> = {
  variable: 'Include variable values',
  secret: 'Include secrets',
};
const ORIGINS: Record<ExportItem['origin'], string> = {
  variable: 'Variable',
  auth: 'Authorization',
  header: 'Header',
  vault: 'Vault',
};

/**
 * The dialog of an export (C-03): the values of variables and the secrets that may go with
 * it, by document, none ticked at first; a group's box ticks all of its items, and each item
 * is ticked on its own. A ticked secret asks for a password, written twice, that seals it.
 */
@Component({
  imports: [TranslocoPipe, FormField],
  changeDetection: ChangeDetectionStrategy.OnPush,
  selector: 'app-export-dialog',
  templateUrl: './export-dialog.html',
  styleUrl: './export-dialog.scss',
})
export class ExportDialog {
  protected readonly state = inject(WorkspaceState);
  protected readonly exports = this.state.saves.exports;
  protected readonly groups = EXPORT_GROUPS;
  protected readonly groupText = GROUPS;
  protected readonly originText = ORIGINS;
  protected readonly chosen = signal<ReadonlySet<string>>(new Set());
  protected readonly model = signal({ password: '', confirmation: '' });
  protected readonly fields = form(this.model);
  private readonly items = computed(() => this.exports.choice()?.items ?? []);
  protected readonly sections = computed(() => exportSections(this.items()));
  protected readonly seals = computed(() => sealsSecrets(this.items(), this.chosen()));
  /** Why it cannot export yet: the password, when a secret is ticked. */
  protected readonly problem = computed(() => {
    const { password, confirmation } = this.model();
    return this.seals() ? passwordProblem(password, confirmation) : '';
  });

  constructor() {
    // Every export starts with nothing ticked and no password.
    effect(() => {
      this.exports.choice();
      untracked(() => {
        this.chosen.set(new Set());
        this.model.set({ password: '', confirmation: '' });
      });
    });
  }

  protected name(document: string) {
    return this.state.documents().find((listed) => listed.id === document)?.name ?? document;
  }
  protected count(group: ExportGroup) {
    return this.items().filter((item) => item.group === group).length;
  }
  protected groupState(group: ExportGroup) {
    return groupState(this.items(), this.chosen(), group);
  }
  protected tickGroup(group: ExportGroup, ticked: boolean) {
    this.chosen.update((chosen) => withGroup(this.items(), chosen, group, ticked));
  }
  protected tick(id: string, ticked: boolean) {
    this.chosen.update((chosen) => withItem(chosen, id, ticked));
  }
  protected async download() {
    if (this.problem()) return;
    const password = this.seals() ? this.model().password : '';
    await this.exports.download([...this.chosen()], password);
  }
}
