import { SharedCloudClient, SharedLink, SharedPlace } from '../domain/shared';
import { CloudSignIns } from './cloud-sign-ins';
import { ExecutionPort, PreferencePort, SecretVaultPort, failureCode } from './ports';
import type { Message } from '../domain/messages';

/** What a poll found: the collections that took a teammate's changes, and every link. */
export interface SharedPoll {
  changed: string[];
  links: SharedLink[];
}

/**
 * What bringing in gave: the collection, and for a folder of a cloud every one and those not;
 * how many collections of Postman were shared as Nexo's next to them, and the new team key
 * they were sealed with, to give to the team.
 */
export interface SharedLinked {
  collection?: string | null;
  collections?: string[];
  skipped?: { name: string; error?: string; errorText?: Message }[];
  converted?: number;
  key?: string | null;
}

/** The preference with the person's own Google client on this device. */
const GOOGLE_CLIENT = 'shared.google.client';
/** The vault secret of the person's own Google client. */
export const GOOGLE_CLIENT_SECRET = 'Google Drive client secret';
/** The preferences with the person's own Microsoft client: a public client, with no secret. */
const MICROSOFT_CLIENT = 'shared.microsoft.client';
const MICROSOFT_TENANT = 'shared.microsoft.tenant';

const memory = (): PreferencePort => {
  const values = new Map<string, string>();
  return { read: (key) => values.get(key), write: (key, value) => void values.set(key, value) };
};

/**
 * The collections shared by the team (C-01): sharing one (a new file, sealed with a new team
 * key unless turned off), bringing one in, keeping them in step and choosing a side of what
 * both people changed. The team key goes to the vault in the backend; it comes back only
 * when the person asks for it to give it to a teammate.
 */
export class SharedUseCases {
  constructor(
    private readonly api: ExecutionPort,
    private readonly preferences: PreferencePort = memory(),
    private readonly vault?: Pick<SecretVaultPort, 'putSecret' | 'removeSecret'>,
    readonly signIns = new CloudSignIns(),
  ) {}

  /** The person's own Google client, when they gave one: Nexo then reaches every file. */
  googleClient(): SharedCloudClient | undefined {
    const id = this.preferences.read(GOOGLE_CLIENT)?.trim();
    return id ? { id, secretName: GOOGLE_CLIENT_SECRET } : undefined;
  }
  /** Keeps the person's own Google client; its secret goes to the vault. No id forgets it. */
  async saveGoogleClient(id: string, secret: string) {
    this.preferences.write(GOOGLE_CLIENT, id.trim());
    if (!id.trim()) await this.vault?.removeSecret(GOOGLE_CLIENT_SECRET).catch(() => {});
    else if (secret) await this.vault?.putSecret(GOOGLE_CLIENT_SECRET, secret);
  }

  /**
   * The person's own Microsoft client, when they gave one, with the directory (`tenant`) of
   * their organization: Nexo then signs in with it instead of its own.
   */
  microsoftClient(): SharedCloudClient | undefined {
    const id = this.preferences.read(MICROSOFT_CLIENT)?.trim();
    const tenant = this.preferences.read(MICROSOFT_TENANT)?.trim();
    return id ? { id, ...(tenant ? { tenant } : {}) } : undefined;
  }
  /** Keeps the person's own Microsoft client; no id forgets it. */
  saveMicrosoftClient(id: string, tenant: string) {
    this.preferences.write(MICROSOFT_CLIENT, id.trim());
    this.preferences.write(MICROSOFT_TENANT, id.trim() ? tenant.trim() : '');
  }

  /** A place of Google Drive or OneDrive with the person's own client. */
  private reached(place: SharedPlace): SharedPlace {
    const client =
      'drive' in place
        ? this.googleClient()
        : 'onedrive' in place
          ? this.microsoftClient()
          : undefined;
    return client ? { ...place, client } : place;
  }

  /**
   * Runs `call`; when Google Drive or OneDrive asks the person to sign in, signs in (picking
   * in Google's file picker the file of the link, or in its folder the collections, or the
   * folder itself when `sharing` there) and runs it once more with what was picked. Google
   * Drive asking again, after the collections were picked, wants the folder: the picker then
   * lets the person pick it, to add there the collections Nexo shares for those of Postman.
   */
  private async signedIn<T>(
    workspace: string,
    place: SharedPlace,
    call: (place: SharedPlace) => Promise<T>,
    sharing = false,
  ): Promise<T> {
    let picked: string[] = [];
    for (let signIns = 0; ; signIns++) {
      try {
        return await call(picked.length ? { ...place, picked } : place);
      } catch (error) {
        if (
          signIns === 2 ||
          failureCode(error) !== 'signin' ||
          !('drive' in place || 'onedrive' in place)
        )
          throw error;
        // OneDrive has no file picker: it is asked once.
        if (signIns && !('drive' in place)) throw error;
        const where = 'drive' in place ? { drive: place.drive } : { onedrive: place.onedrive };
        const signedIn = await this.signIns.signIn((openBrowser) =>
          this.api.execute('shared.signin', {
            workspace,
            ...where,
            ...(place.client ? { client: place.client } : {}),
            ...(sharing || signIns ? { sharing: true } : {}),
            openBrowser,
          }),
        );
        if (!signedIn) throw error;
        if ('drive' in place) picked = [...picked, ...(signedIn.picked ?? [])];
      }
    }
  }

  /** Signs in to Google Drive or OneDrive again for a collection shared there. */
  async signIn(workspace: string, collection: string): Promise<boolean> {
    const signedIn = await this.signIns.signIn((openBrowser) =>
      this.api.execute('shared.signin', { workspace, collection, openBrowser }),
    );
    return !!signedIn;
  }

  async status(workspace: string): Promise<SharedLink[]> {
    return (await this.api.execute<{ links: SharedLink[] }>('shared.status', { workspace })).links;
  }
  /** The files that changed; a server is asked only when the workspace is `opening`. */
  async poll(workspace: string, opening = false): Promise<SharedPoll> {
    const answer = await this.api.execute<Partial<SharedPoll>>('shared.poll', {
      workspace,
      ...(opening ? { opening } : {}),
    });
    return { changed: answer.changed ?? [], links: answer.links ?? [] };
  }
  share(
    workspace: string,
    collection: string,
    place: SharedPlace,
    encrypt: boolean,
    environments: readonly string[],
  ): Promise<{ collection: string; key?: string | null }> {
    return this.signedIn(
      workspace,
      this.reached(place),
      (where) =>
        this.api.execute('shared.share', {
          workspace,
          collection,
          ...where,
          encrypt,
          environments,
        }),
      true,
    );
  }
  link(workspace: string, place: SharedPlace, key?: string): Promise<SharedLinked> {
    return this.signedIn(workspace, this.reached(place), (where) =>
      this.api.execute('shared.link', {
        workspace,
        ...where,
        ...(key?.trim() ? { key: key.trim() } : {}),
      }),
    );
  }
  async sync(workspace: string, collection: string): Promise<SharedLink[]> {
    return (
      await this.api.execute<{ links: SharedLink[] }>('shared.sync', { workspace, collection })
    ).links;
  }
  async resolve(
    workspace: string,
    collection: string,
    id: string,
    keep: 'mine' | 'theirs',
  ): Promise<SharedLink[]> {
    return (
      await this.api.execute<{ links: SharedLink[] }>('shared.resolve', {
        workspace,
        collection,
        id,
        keep,
      })
    ).links;
  }
  async unlink(workspace: string, collection: string): Promise<SharedLink[]> {
    return (
      await this.api.execute<{ links: SharedLink[] }>('shared.unlink', { workspace, collection })
    ).links;
  }
  /** The team key, to give it to a teammate. */
  async key(workspace: string, collection: string): Promise<string> {
    return (
      (await this.api.execute<{ key?: string | null }>('shared.key', { workspace, collection }))
        .key ?? ''
    );
  }
}
