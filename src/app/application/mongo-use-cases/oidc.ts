import { DEFAULT_OIDC_REDIRECT_URI } from '../../domain/mongo';
import { OidcSignIns, oidcSignInOf } from '../oidc-sign-ins';
import type { ExecuteArgs } from '../ports';
import type { MongoPorts } from './payload';

/** Where the browser returns for the connection a call names. */
function redirectUri(payload: unknown): string {
  const connection = (payload as { connection?: { oidc?: { redirectUri?: string } } } | undefined)
    ?.connection;
  return connection?.oidc?.redirectUri?.trim() || DEFAULT_OIDC_REDIRECT_URI;
}

/**
 * The engine with MONGODB-OIDC sign-ins: a call the server refuses until the person signs
 * in goes once more after the sign-in. A server asks before it runs the command, so the call
 * did nothing yet; what runs in several commands (an import that clears its collection
 * first, upserts) does the same when it runs again.
 */
export function withOidcSignIn(api: MongoPorts, signIns: OidcSignIns): MongoPorts {
  return {
    // Without await on the way of an answer: it arrives when the engine's would.
    execute: <T>(...args: ExecuteArgs): Promise<T> =>
      api.execute<T>(...args).catch(async (error: unknown) => {
        const request = oidcSignInOf(error, redirectUri(args[1]));
        if (!request || !(await signIns.signIn(request))) throw error;
        return api.execute<T>(...args);
      }),
    save: (...args) => api.save(...args),
    remove: (...args) => api.remove(...args),
    document: (...args) => api.document(...args),
    putSecret: (...args) => api.putSecret(...args),
    removeSecret: (...args) => api.removeSecret(...args),
  };
}
