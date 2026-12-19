// End-to-end test of a collection shared in OneDrive (C-02), on the Graph of
// onedrive-fixture.mjs: shared in a folder with the person's own Microsoft client, which asks
// to sign in in the browser first; a teammate's change comes with Reload, and sharing stops.
// axe finds nothing serious in the dialogs.
import { expect, test } from './fixture.mjs';
import { violations } from './helpers.mjs';
import { ONEDRIVE_FOLDER } from './onedrive-fixture.mjs';

test("a collection shared in OneDrive signs in first and brings a teammate's change", async ({
  page,
  nexo,
}) => {
  await nexo.signIn(page);
  await page.getByRole('button', { name: 'Create collection' }).first().click();
  await page.getByPlaceholder('Give it a name').fill('OneDrive API');
  await page.getByRole('button', { name: 'Create', exact: true }).click();
  const collection = page.locator('.collection', { hasText: 'OneDrive API' });
  await collection.getByLabel('Collection actions').click();
  await collection.getByRole('button', { name: 'Share with the team…' }).click();
  const share = page.getByRole('dialog', { name: 'Share with the team' });
  await share.getByLabel('Where the team keeps it').selectOption('onedrive');
  await share.getByLabel('Link of the folder in OneDrive').fill(ONEDRIVE_FOLDER);
  await share.getByText('Your own Microsoft client').click();
  await share.getByLabel('Client ID').fill('11111111-2222-3333-4444-555555555555');
  await share.getByLabel('Directory (tenant)').fill('contoso.com');
  await share.getByRole('button', { name: 'Save the client' }).click();
  await expect(
    page.getByRole('strong').filter({ hasText: 'Your Microsoft client is saved' }),
  ).toBeVisible();
  await share.getByLabel('Encrypt it with a team key').uncheck();
  expect(await violations(page)).toEqual([]);

  // OneDrive asks to sign in: the sign-in shows, and the browser (played here) comes back.
  const started = page.waitForResponse((response) =>
    response.url().includes('/execute/shared.signin'),
  );
  await share.getByRole('button', { name: 'Share the collection' }).click();
  const { authorizationUrl } = await (await started).json();
  const signIn = page.getByRole('dialog', { name: 'Sign in to OneDrive' });
  await expect(signIn).toBeVisible();
  expect(await violations(page)).toEqual([]);
  const back = await fetch(authorizationUrl, { redirect: 'manual' });
  expect((await fetch(back.headers.get('location'))).status).toBe(200);
  await expect(signIn).toBeHidden();
  await expect(share).toBeHidden();
  const mark = collection.getByRole('button', { name: 'Shared with the team' });
  await expect(mark).toBeVisible();
  const [[id, file]] = [...nexo.onedrive.items].filter(([, each]) =>
    each.name.startsWith('OneDrive'),
  );
  expect(file.name).toBe('OneDrive API.nexo-collection');

  // A teammate's Nexo writes the file; this one hears of it on Reload.
  const written = JSON.parse(file.body);
  written.content.collection.item.push({
    id: 'from-onedrive',
    name: 'Added in OneDrive',
    request: { method: 'GET', url: 'https://api.test/onedrive' },
  });
  nexo.onedrive.write(id, JSON.stringify(written));
  await mark.click();
  const sharing = page.getByRole('dialog', { name: 'Sharing' });
  await expect(sharing).toContainText('OneDrive');
  expect(await violations(page)).toEqual([]);
  await sharing.getByRole('button', { name: 'Reload' }).click();
  await expect(collection.locator('.tree-row', { hasText: 'Added in OneDrive' })).toBeVisible();
  page.once('dialog', (dialog) => dialog.accept());
  await sharing.getByRole('button', { name: 'Stop sharing' }).click();
  await expect(sharing).toBeHidden();
});
