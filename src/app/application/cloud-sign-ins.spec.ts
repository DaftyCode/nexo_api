import { CloudSignInStart, CloudSignIns } from './cloud-sign-ins';

describe('the sign-ins to Google Drive', () => {
  it('signs in through the interface once it can, and not before', async () => {
    const signIns = new CloudSignIns();
    const start = vi.fn<CloudSignInStart>(async () => ({
      session: 's',
      authorizationUrl: 'x',
      mode: 'loopback',
      redirectUri: 'http://127.0.0.1:1/',
      opened: true,
    }));
    expect(await signIns.signIn(start)).toBeUndefined();
    signIns.signInWith(async (begin) => {
      await begin(true);
      return { picked: ['file-1'] };
    });
    expect(await signIns.signIn(start)).toEqual({ picked: ['file-1'] });
    expect(start).toHaveBeenCalledWith(true);
  });
});
