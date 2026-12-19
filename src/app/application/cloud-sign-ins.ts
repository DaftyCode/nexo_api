import type { OAuth2SignIn } from '../domain/auth';

/**
 * Sign-ins to Google Drive and OneDrive (C-02). The engine starts them, always in the system
 * browser (Google refuses a sign-in in a window of an app); the interface shows them until
 * they end, and those of Google give back the files the person picked in its file picker.
 */

/** Starts the sign-in; the system browser opens by itself when `openBrowser`. */
export type CloudSignInStart = (openBrowser: boolean) => Promise<OAuth2SignIn>;

/** What a finished sign-in gives: the files picked in Google's file picker. */
export interface CloudSignedIn {
  picked: string[];
}

/** Shows a sign-in until it ends; `undefined` when the person cancels it. */
export type CloudSignIn = (start: CloudSignInStart) => Promise<CloudSignedIn | undefined>;

/** Who shows the sign-ins to the clouds: the interface, once it can. */
export class CloudSignIns {
  private handler?: CloudSignIn;

  signInWith(handler: CloudSignIn) {
    this.handler = handler;
  }

  /** Signs in; `undefined` when nobody can show a sign-in or the person cancels it. */
  signIn(start: CloudSignInStart): Promise<CloudSignedIn | undefined> {
    return this.handler ? this.handler(start) : Promise.resolve(undefined);
  }
}
