import { TranslocoPipe } from '@jsverse/transloco';
import {
  ChangeDetectionStrategy,
  Component,
  computed,
  effect,
  inject,
  input,
  signal,
  untracked,
} from '@angular/core';
import { FieldTree, FormField } from '@angular/forms/signals';
import { cloudLink } from '../domain/shared';
import { SharedForm } from './shared-form';
import { SharedState } from './shared-state';
import { WorkspaceState, success } from './workspace-state';

const EXAMPLES = {
  drive: 'https://drive.google.com/drive/folders/…',
  onedrive: 'https://1drv.ms/f/…',
};

/**
 * Where a shared collection is in a cloud (C-02): the link of its file or folder in Google
 * Drive or OneDrive, what Nexo does with it, and the person's own client of that cloud.
 */
@Component({
  imports: [TranslocoPipe, FormField],
  changeDetection: ChangeDetectionStrategy.OnPush,
  selector: 'app-shared-cloud',
  templateUrl: './shared-cloud.html',
})
export class SharedCloud {
  readonly fields = input.required<FieldTree<SharedForm>>();
  /** Sharing a collection: the link has to be of a folder. */
  readonly sharing = input(false);
  private readonly shared = inject(SharedState);
  private readonly state = inject(WorkspaceState);
  protected readonly cloud = computed(() =>
    this.fields().where().value() === 'onedrive' ? 'onedrive' : 'drive',
  );
  protected readonly link = computed(() => cloudLink(this.cloud(), this.fields().cloud().value()));
  protected readonly example = computed(() => EXAMPLES[this.cloud()]);
  /** Whether the person's own client is the one Nexo signs in with. */
  protected readonly ownClient = signal(false);
  protected readonly error = signal('');

  constructor() {
    effect(() => {
      const cloud = this.cloud();
      untracked(() => {
        const client =
          cloud === 'drive' ? this.shared.googleClient() : this.shared.microsoftClient();
        const fields = this.fields();
        this.ownClient.set(!!client);
        this.error.set('');
        fields.clientId().value.set(client?.id ?? '');
        fields.tenant().value.set(client?.tenant ?? '');
        fields.clientSecret().value.set('');
      });
    });
  }

  /** Keeps the person's own client (a secret of Google in the vault), or forgets it. */
  protected async saveClient() {
    this.error.set('');
    const fields = this.fields();
    const id = fields.clientId().value().trim();
    try {
      if (this.cloud() === 'drive') {
        await this.shared.saveGoogleClient(id, fields.clientSecret().value());
        this.state.tell(
          success(id ? 'Your Google client is saved' : "Nexo's Google client is used"),
        );
      } else {
        this.shared.saveMicrosoftClient(id, fields.tenant().value());
        this.state.tell(
          success(id ? 'Your Microsoft client is saved' : "Nexo's Microsoft client is used"),
        );
      }
      this.ownClient.set(!!id);
      fields.clientSecret().value.set('');
    } catch (error) {
      this.error.set(this.state.describe(error));
    }
  }
}
