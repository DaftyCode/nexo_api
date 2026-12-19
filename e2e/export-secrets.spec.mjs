// End-to-end test of an export with the values and secrets chosen (C-03): nothing ticked at
// first, the ticked secret sealed with a password written twice and out of the file's text,
// and the import asking that password, again after a wrong one, so that the request works
// with nothing to fill in. axe finds nothing serious in either dialog.
import { readFile } from 'node:fs/promises';
import { expect, test } from './fixture.mjs';
import { violations } from './helpers.mjs';

// The collections this test imports stay out of the server of other files.
test.use({ ownServer: 'exports' });

const payments = (echo) => ({
  info: {
    name: 'Payments',
    schema: 'https://schema.getpostman.com/json/collection/v2.1.0/collection.json',
  },
  variable: [
    { key: 'base', value: echo },
    { key: 'client_secret', value: 's3cret-value' },
  ],
  item: [
    {
      name: 'Charge',
      request: {
        method: 'GET',
        url: '{{base}}/charge',
        header: [{ key: 'Authorization', value: 'Bearer {{client_secret}}' }],
      },
    },
  ],
});

async function importText(page, content) {
  await page.getByRole('button', { name: 'Import' }).first().click();
  await page.getByLabel('Import content').fill(content);
  await page.getByRole('button', { name: 'Import', exact: true }).last().click();
}

test('an export seals the secrets ticked, and the import asks their password', async ({
  page,
  nexo,
}, info) => {
  // The export and each import derive the key of the password (PBKDF2, 600 000 rounds) in
  // the unoptimised build of nexo-server the tests use.
  test.setTimeout(150_000);
  await nexo.signIn(page);
  await importText(page, JSON.stringify(payments(nexo.echo)));
  const collection = page.locator('.collection', { hasText: 'Payments' });
  await collection.getByLabel('Collection actions').click();
  await page.getByRole('button', { name: 'Export collection' }).click();

  const dialog = page.getByRole('dialog', { name: 'Export' });
  await expect(dialog.getByLabel('Include variable values (1)')).not.toBeChecked();
  await expect(dialog.getByLabel('Include secrets (1)')).not.toBeChecked();
  await dialog.getByLabel('Include variable values (1)').check();
  await dialog.getByLabel('client_secret').check();
  await expect(dialog.getByRole('button', { name: 'Export', exact: true })).toBeDisabled();
  await dialog.getByLabel('Password', { exact: true }).fill('team password');
  await dialog.getByLabel('Repeat the password').fill('team password');
  expect(await violations(page)).toEqual([]);
  const downloading = page.waitForEvent('download');
  await dialog.getByRole('button', { name: 'Export', exact: true }).click();
  const download = await downloading;
  expect(download.suggestedFilename()).toBe('Payments.collection.json');
  const file = info.outputPath(download.suggestedFilename());
  await download.saveAs(file);
  const exported = await readFile(file, 'utf8');
  expect(exported).not.toContain('s3cret-value');
  expect(exported).toContain('"nexo": "nexo-secrets"');
  expect(exported).toContain(nexo.echo);

  await importText(page, exported);
  const asking = page.getByRole('dialog', { name: 'Secrets of the file' });
  await asking.getByLabel('Password').fill('wrong password');
  await asking.getByRole('button', { name: 'Bring the secrets' }).click();
  await expect(asking.getByRole('alert')).toHaveText(
    'The password does not open the secrets of this file',
  );
  expect(await violations(page)).toEqual([]);
  await asking.getByLabel('Password').fill('team password');
  await asking.getByRole('button', { name: 'Bring the secrets' }).click();
  await expect(asking).toBeHidden();
  await expect(page.locator('.collection', { hasText: 'Payments' })).toHaveCount(2);

  await page.locator('.collection', { hasText: 'Payments' }).last().getByText('Charge').click();
  await page.getByRole('button', { name: 'Send' }).first().click();
  await expect(page.getByRole('status').filter({ hasText: '200' })).toBeVisible();
  await expect(page.locator('app-response-view')).toContainText('Bearer s3cret-value');
});
