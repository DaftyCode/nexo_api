import { TestBed } from '@angular/core/testing';
import { testProviders } from '../testing/providers';
import { OAuth2SignInDialog } from './oauth2-sign-in';
import { WorkspaceState } from './workspace-state';

describe('OAuth2SignInDialog', () => {
  it("says a sign-in to Google Drive or OneDrive, and how to use Google's file picker", async () => {
    TestBed.configureTestingModule({ providers: testProviders(), imports: [OAuth2SignInDialog] });
    const state = TestBed.inject(WorkspaceState);
    const fixture = TestBed.createComponent(OAuth2SignInDialog);
    const root = fixture.nativeElement as HTMLElement;
    const signIn = {
      session: 's1',
      authorizationUrl: 'https://accounts.google.com/o/oauth2/v2/auth',
      mode: 'loopback' as const,
      redirectUri: 'http://127.0.0.1:50123/',
      opened: true,
      systemBrowser: true,
    };
    state.oauth2SignIn.set({ ...signIn, picker: true });
    await fixture.whenStable();
    expect(root.querySelector('h2')?.textContent).toContain('Sign in to Google Drive');
    expect(root.querySelector('[role="dialog"]')?.getAttribute('aria-label')).toBe(
      'Sign in to Google Drive',
    );
    expect(root.textContent).toContain('select all its collections');
    // With the person's own client there is no picker to explain.
    state.oauth2SignIn.set(signIn);
    await fixture.whenStable();
    expect(root.textContent).not.toContain('select all its collections');
    state.oauth2SignIn.set({ ...signIn, provider: 'onedrive' });
    await fixture.whenStable();
    expect(root.querySelector('h2')?.textContent).toContain('Sign in to OneDrive');
    expect(root.querySelector('[role="dialog"]')?.getAttribute('aria-label')).toBe(
      'Sign in to OneDrive',
    );
    state.oauth2SignIn.set({ ...signIn, systemBrowser: false });
    await fixture.whenStable();
    expect(root.querySelector('h2')?.textContent).toContain('Sign in with OAuth 2.0');
  });
});
