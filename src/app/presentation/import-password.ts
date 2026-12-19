import { TranslocoPipe } from '@jsverse/transloco';
import {
  ChangeDetectionStrategy,
  Component,
  effect,
  inject,
  signal,
  untracked,
} from '@angular/core';
import { FormField, form } from '@angular/forms/signals';
import { WRONG_PASSWORD } from '../domain/export-choice';
import { WorkspaceState } from './workspace-state';

/**
 * The password of the secrets a file brings sealed (C-03), asked while it is imported: with
 * it they come in their place, hidden; without it the file comes without them. A wrong one
 * says so and asks again.
 */
@Component({
  imports: [TranslocoPipe, FormField],
  changeDetection: ChangeDetectionStrategy.OnPush,
  selector: 'app-import-password',
  templateUrl: './import-password.html',
})
export class ImportPassword {
  protected readonly exports = inject(WorkspaceState).saves.exports;
  protected readonly wrong = WRONG_PASSWORD;
  protected readonly model = signal({ password: '' });
  protected readonly fields = form(this.model);

  constructor() {
    // Each question starts empty.
    effect(() => {
      this.exports.asking();
      untracked(() => this.model.set({ password: '' }));
    });
  }

  protected answer(password: string | undefined) {
    if (password === '') return;
    this.exports.asking()?.answer(password);
  }
}
