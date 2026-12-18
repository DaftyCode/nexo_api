// End-to-end test of a collection shared in Google Drive (C-02), on the Drive of
// drive-fixture.mjs: shared in a folder with the person's own Google client, which asks to
// sign in in the browser first; a teammate's change comes with Reload, and sharing stops.
// axe finds nothing serious in the dialogs.
import { expect, test } from './fixture.mjs';
import { violations } from './helpers.mjs';

const FOLDER = '138LlbKjus1nS5Yw2pgRG3av5XHhwXq7l';

test("a collection shared in Google Drive signs in first and brings a teammate's change", async ({
  page,
  nexo,
}) => {
  await nexo.signIn(page);
  await page.getByRole('button', { name: 'Create collection' }).first().click();
  await page.getByPlaceholder('Give it a name').fill('Drive API');
  await page.getByRole('button', { name: 'Create', exact: true }).click();
  const collection = page.locator('.collection', { hasText: 'Drive API' });
  await collection.getByLabel('Collection actions').click();
  await collection.getByRole('button', { name: 'Share with the team…' }).click();
  const share = page.getByRole('dialog', { name: 'Share with the team' });
  await share.getByLabel('Where the team keeps it').selectOption('drive');
  await share
    .getByLabel('Link of the folder in Google Drive')
    .fill(`https://drive.google.com/drive/folders/${FOLDER}?usp=sharing`);
  await share.getByText('Your own Google client').click();
  await share.getByLabel('Client ID').fill('own.apps.googleusercontent.com');
  await share.getByLabel('Client secret').fill('GOCSPX-e2e');
  await share.getByRole('button', { name: 'Save the client' }).click();
  await expect(
    page.getByRole('strong').filter({ hasText: 'Your Google client is saved' }),
  ).toBeVisible();
  await share.getByLabel('Encrypt it with a team key').uncheck();
  expect(await violations(page)).toEqual([]);

  // Drive asks to sign in: the sign-in shows, and the browser (played here) comes back.
  const started = page.waitForResponse((response) =>
    response.url().includes('/execute/shared.signin'),
  );
  await share.getByRole('button', { name: 'Share the collection' }).click();
  const { authorizationUrl } = await (await started).json();
  const signIn = page.getByRole('dialog', { name: 'Sign in to Google Drive' });
  await expect(signIn).toBeVisible();
  expect(await violations(page)).toEqual([]);
  const back = await fetch(authorizationUrl, { redirect: 'manual' });
  expect((await fetch(back.headers.get('location'))).status).toBe(200);
  await expect(signIn).toBeHidden();
  await expect(share).toBeHidden();
  const mark = collection.getByRole('button', { name: 'Shared with the team' });
  await expect(mark).toBeVisible();
  const [file] = [...nexo.drive.files.values()].filter((each) => each.name.startsWith('Drive'));
  expect([file.name, file.parent]).toEqual(['Drive API.nexo-collection', FOLDER]);

  // A teammate's Nexo writes the file; this one hears of it on Reload.
  const written = JSON.parse(file.revisions.at(-1).body);
  written.content.collection.item.push({
    id: 'from-drive',
    name: 'Added in Drive',
    request: { method: 'GET', url: 'https://api.test/drive' },
  });
  nexo.drive.write(file, JSON.stringify(written));
  await mark.click();
  const sharing = page.getByRole('dialog', { name: 'Sharing' });
  await expect(sharing).toContainText('Google Drive');
  await expect(sharing).toContainText(file.id);
  expect(await violations(page)).toEqual([]);
  await sharing.getByRole('button', { name: 'Reload' }).click();
  await expect(collection.locator('.tree-row', { hasText: 'Added in Drive' })).toBeVisible();
  page.once('dialog', (dialog) => dialog.accept());
  await sharing.getByRole('button', { name: 'Stop sharing' }).click();
  await expect(sharing).toBeHidden();
});
