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
import { NATIVE_FILES } from '../composition/providers';
import { SharedPlace, driveLink, sharedFileName, sharedPath } from '../domain/shared';
import { SharedState } from './shared-state';
import { WorkspaceState, success } from './workspace-state';
import { MessagePipe } from './message-pipe';

/** What the dialog's fields hold. */
interface SharedForm {
  /** A file in a synced folder or on a network drive, on a server, or in Google Drive. */
  where: 'folder' | 'url' | 'drive';
  path: string;
  url: string;
  /** The link of a file or a folder of Google Drive. */
  drive: string;
  /** The person's own Google client. */
  clientId: string;
  clientSecret: string;
  scheme: 'none' | 'basic' | 'bearer';
  user: string;
  secret: string;
  key: string;
  encrypt: boolean;
  environments: string[];
}
const empty = (): SharedForm => ({
  where: 'folder',
  path: '',
  url: '',
  drive: '',
  clientId: '',
  clientSecret: '',
  scheme: 'none',
  user: '',
  secret: '',
  key: '',
  encrypt: true,
  environments: [],
});

/**
 * The dialog of the collections shared by the team (C-01): bringing one in from its file
 * (with the team key when it is sealed), sharing one (where its file goes, sealed or not, and
 * the environments that go with it, then the team key to give), or how one is shared (its
 * file, what both people changed to choose, reload, the team key again, stop sharing). Each
 * mode says how sharing works.
 */
@Component({
  imports: [MessagePipe, TranslocoPipe, FormField],
  changeDetection: ChangeDetectionStrategy.OnPush,
  selector: 'app-shared-dialog',
  templateUrl: './shared-dialog.html',
  styleUrl: './shared-dialog.scss',
})
export class SharedDialog {
  protected readonly shared = inject(SharedState);
  protected readonly state = inject(WorkspaceState);
  private readonly files = inject(NATIVE_FILES, { optional: true });
  protected readonly chooses = !!this.files?.available;
  protected readonly model = signal<SharedForm>(empty());
  protected readonly fields = form(this.model);
  protected readonly error = signal('');
  /** The team key of a collection just shared, or asked for again. */
  protected readonly key = signal('');
  /** The collections of a folder of Google Drive that could not come in. */
  protected readonly skipped = signal<string[]>([]);
  /** Whether the person's own Google client is the one Nexo signs in with. */
  protected readonly ownClient = signal(false);
  /** What the link of Google Drive names, when it is one. */
  protected readonly drive = computed(() => driveLink(this.model().drive));
  protected readonly collection = computed(() => {
    const dialog = this.shared.dialog();
    const id = dialog && 'collection' in dialog ? dialog.collection : '';
    return this.state.collections().find((document) => document.id === id);
  });
  protected readonly link = computed(() =>
    this.shared.byCollection().get(this.collection()?.id ?? ''),
  );
  /** The file, the server or the link of Drive (a folder, to share) is said. */
  protected readonly ready = computed(() => {
    const model = this.model();
    if (model.where === 'drive') {
      const link = this.drive();
      return !!link && (this.shared.dialog()?.mode !== 'share' || link.target === 'folder');
    }
    return !!(model.where === 'url' ? model.url : model.path).trim();
  });

  /** Where the file is, with how Nexo signs in to its server. */
  private place(): SharedPlace {
    const { where, path, url, drive, scheme, user, secret } = this.model();
    if (where === 'folder') return { path: sharedPath(path) };
    if (where === 'drive') return { drive: drive.trim() };
    return {
      url: url.trim(),
      ...(scheme === 'none' ? {} : { credential: { scheme, user: user.trim(), secret } }),
    };
  }

  constructor() {
    effect(() => {
      const dialog = this.shared.dialog();
      untracked(() => {
        this.error.set('');
        this.key.set('');
        this.skipped.set([]);
        const name = this.collection()?.name;
        const client = this.shared.googleClient();
        this.ownClient.set(!!client);
        this.model.set({
          ...empty(),
          path: dialog?.mode === 'share' && name ? sharedFileName(name) : '',
          clientId: client?.id ?? '',
        });
      });
    });
  }

  protected close() {
    this.shared.dialog.set(undefined);
  }

  private async attempt(action: () => Promise<void>) {
    this.error.set('');
    try {
      await action();
    } catch (error) {
      this.error.set(this.state.describe(error));
    }
  }

  /** The file, chosen in the desktop dialog: to open, or where to save. */
  protected async choose() {
    const saving = this.shared.dialog()?.mode === 'share';
    const proposed = sharedFileName(this.collection()?.name ?? '');
    const path = await this.files?.choose(saving ? 'save' : 'open', saving ? proposed : undefined);
    if (path) this.model.update((model) => ({ ...model, path }));
  }

  protected toggleEnvironment(id: string, on: boolean) {
    this.model.update((model) => ({
      ...model,
      environments: on
        ? [...model.environments, id]
        : model.environments.filter((each) => each !== id),
    }));
  }

  protected bringIn() {
    return this.attempt(async () => {
      const linked = await this.shared.link(this.place(), this.model().key);
      const brought = linked.collections?.length;
      this.state.tell(
        brought === undefined
          ? success('Shared collection brought in')
          : success('Shared collections brought in', 'shared.brought', { v0: String(brought) }),
      );
      const skipped = (linked.skipped ?? []).map((each) => each.name);
      this.skipped.set(skipped);
      if (!skipped.length) this.close();
    });
  }

  /** Keeps the person's own Google client (its secret in the vault), or forgets it. */
  protected saveClient() {
    return this.attempt(async () => {
      const { clientId, clientSecret } = this.model();
      await this.shared.saveGoogleClient(clientId, clientSecret);
      this.ownClient.set(!!clientId.trim());
      this.model.update((model) => ({ ...model, clientSecret: '' }));
      this.state.tell(
        success(clientId.trim() ? 'Your Google client is saved' : "Nexo's Google client is used"),
      );
    });
  }

  /** Signs in to Google Drive again for the collection, then reloads it. */
  protected signIn() {
    return this.attempt(async () => {
      await this.shared.signIn(this.collection()!.id);
    });
  }

  protected share() {
    return this.attempt(async () => {
      const collection = this.collection();
      if (!collection) return;
      const { encrypt, environments } = this.model();
      const key = await this.shared.share(collection.id, this.place(), encrypt, environments);
      this.state.tell(success('Collection shared with the team'));
      if (key) this.key.set(key);
      else this.close();
    });
  }

  protected reload() {
    return this.attempt(async () => {
      await this.shared.sync(this.collection()!.id);
      this.state.tell(success('Reloaded from the shared file'));
    });
  }

  protected resolve(id: string, keep: 'mine' | 'theirs') {
    return this.attempt(() => this.shared.resolve(this.collection()!.id, id, keep));
  }

  protected showKey() {
    return this.attempt(async () => this.key.set(await this.shared.key(this.collection()!.id)));
  }

  protected copyKey() {
    void globalThis.navigator?.clipboard?.writeText(this.key());
    this.state.tell(success('Copied to the clipboard'));
  }

  protected unlink() {
    if (
      !this.state.confirm(
        'Stop sharing this collection? It stays here and its file stays for the team.',
      )
    )
      return;
    return this.attempt(async () => {
      await this.shared.unlink(this.collection()!.id);
      this.state.tell(success('The collection is no longer shared'));
      this.close();
    });
  }
}
