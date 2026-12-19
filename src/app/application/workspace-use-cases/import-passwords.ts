/**
 * The password of the secrets an import brings sealed (C-03). The interface asks it; until it
 * can, or when the person does not give one, the file comes without its secrets.
 */

/** Asks the password; `wrong` when the last one did not open the secrets. */
export type ImportPasswordAsk = (wrong: boolean) => Promise<string | undefined>;

/** Who asks the person the password of an import: the interface, once it can. */
export class ImportPasswords {
  private handler?: ImportPasswordAsk;

  askWith(handler: ImportPasswordAsk) {
    this.handler = handler;
  }

  /** The password the person gives; `undefined` to bring the file in without its secrets. */
  ask(wrong: boolean): Promise<string | undefined> {
    return this.handler ? this.handler(wrong) : Promise.resolve(undefined);
  }
}
