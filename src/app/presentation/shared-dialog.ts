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
import { SharedPlace, cloudLink, sharedFileName, sharedPath } from '../domain/shared';
import type { SharedLinked } from '../application/shared-use-cases';
import { SharedCloud } from './shared-cloud';
import { emptySharedForm } from './shared-form';
import { SharedState } from './shared-state';
import { WorkspaceState, success } from './workspace-state';
import { MessagePipe } from './message-pipe';

/**
 * The dialog of the collections shared by the team (C-01): bringing one in from its file
 * (with the team key when it is sealed), sharing one (where its file goes, sealed or not, and
 * the environments that go with it, then the team key to give), or how one is shared (its
 * file, what both people changed to choose, reload, the team key again, stop sharing). Each
 * mode says how sharing works.
 */
@Component({
  imports: [MessagePipe, TranslocoPipe, FormField, SharedCloud],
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
  protected readonly model = signal(emptySharedForm());
  protected readonly fields = form(this.model);
  protected readonly error = signal('');
  /** The team key of a collection just shared, or asked for again. */
  protected readonly key = signal('');
  /** The collections of a folder of a cloud that could not come in, each with why. */
  protected readonly skipped = signal<NonNullable<SharedLinked['skipped']>>([]);
  /** How many collections of Postman were just shared as Nexo's next to them. */
  protected readonly converted = signal(0);
  protected readonly collection = computed(() => {
    const dialog = this.shared.dialog();
    const id = dialog && 'collection' in dialog ? dialog.collection : '';
    return this.state.collections().find((document) => document.id === id);
  });
  protected readonly link = computed(() =>
    this.shared.byCollection().get(this.collection()?.id ?? ''),
  );
  /** The file, the server or the link of a cloud (a folder, to share) is said. */
  protected readonly ready = computed(() => {
    const model = this.model();
    if (model.where === 'drive' || model.where === 'onedrive') {
      const link = cloudLink(model.where, model.cloud);
      return !!link && (this.shared.dialog()?.mode !== 'share' || link.target !== 'file');
    }
    return !!(model.where === 'url' ? model.url : model.path).trim();
  });

  /** Where the file is, with how Nexo signs in to its server. */
  private place(): SharedPlace {
    const { where, path, url, cloud, scheme, user, secret } = this.model();
    if (where === 'folder') return { path: sharedPath(path) };
    if (where === 'drive') return { drive: cloud.trim() };
    if (where === 'onedrive') return { onedrive: cloud.trim() };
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
        this.converted.set(0);
        const name = this.collection()?.name;
        this.model.set({
          ...emptySharedForm(),
          path: dialog?.mode === 'share' && name ? sharedFileName(name) : '',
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
      // Nothing that came in is not told as brought in: what did not says why below.
      if (brought !== 0) {
        const title =
          brought === undefined ? 'Shared collection brought in' : 'Shared collections brought in';
        if (linked.converted) this.state.tell(success(title, 'shared.converted.toast'));
        else if (brought === undefined) this.state.tell(success(title));
        else this.state.tell(success(title, 'shared.brought', { v0: String(brought) }));
      }
      const skipped = linked.skipped ?? [];
      this.skipped.set(skipped);
      this.converted.set(linked.converted ?? 0);
      // A new team key seals those shared for the collections of Postman: the person gives it.
      this.key.set(linked.key ?? '');
      if (!skipped.length && !linked.key) this.close();
    });
  }

  /** Signs in to its cloud again for the collection, then reloads it. */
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
