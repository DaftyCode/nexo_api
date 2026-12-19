// End-to-end tests of the imports from other API clients: a Bruno collection folder chosen
// in the dialog, in `.bru` files or YAML, the ZIP of a whole workspace exported and
// imported back, and an Insomnia 11 collection pasted and sent with its environment.
import { fileURLToPath } from 'node:url';
import { expect, test } from './fixture.mjs';
import { violations } from './helpers.mjs';

// The workspaces these tests create stay out of the server of other files.
test.use({ ownServer: 'imports' });

const fixtures = '../backend/crates/nexo-engine/src/interchange/tools/fixtures/';

/** Each test imports into a workspace of its own, so what another test imported is not there. */
async function newWorkspace(page, name) {
  await page.getByRole('button', { name: 'Create workspace' }).click();
  const dialog = page.getByRole('dialog', { name: 'Create workspace' });
  await dialog.getByLabel('Name').fill(name);
  await dialog.getByRole('button', { name: 'Create', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(
    page.getByRole('combobox', { name: 'Workspace' }).locator('option:checked'),
  ).toHaveText(name);
}

for (const [format, folder] of [
  ['.bru files', 'bruno'],
  ['YAML', 'bruno-yml'],
]) {
  test(`a Bruno collection folder in ${format} is imported with its report`, async ({
    page,
    nexo,
  }) => {
    await nexo.signIn(page);
    await newWorkspace(page, `Bruno ${format}`);
    await page.getByRole('button', { name: 'Import' }).first().click();
    await page
      .locator('input[webkitdirectory]')
      .setInputFiles(fileURLToPath(new URL(`${fixtures}${folder}`, import.meta.url)));
    const dialog = page.getByRole('dialog', { name: 'Import report' });
    await expect(dialog).toContainText(
      'Imported from Bruno. Requests: 5, folders: 1, environments: 1.',
    );
    await expect(dialog).toContainText('Files to choose again: Upload photo');
    expect(await violations(page)).toEqual([]);
    await dialog.getByRole('button', { name: 'Close', exact: true }).click();
    const collection = page.locator('.collection', { hasText: 'Pet Store' });
    await expect(collection).toBeVisible();
    await expect(collection.getByText('People', { exact: true })).toBeVisible();
    await expect(page.getByRole('combobox', { name: 'Environment' })).toContainText('Local');
  });
}

test('the whole workspace is exported as a ZIP and imported back', async ({ page, nexo }, info) => {
  await nexo.signIn(page);
  await newWorkspace(page, 'Round trip');
  await page.getByRole('button', { name: 'Import' }).first().click();
  await page
    .locator('input[webkitdirectory]')
    .setInputFiles(fileURLToPath(new URL(`${fixtures}bruno-yml`, import.meta.url)));
  const report = page.getByRole('dialog', { name: 'Import report' });
  await report.getByRole('button', { name: 'Close', exact: true }).click();
  await page.locator('button[title^="Download every collection"]').click();
  // Its variables have values, which stay out unless ticked.
  const exporting = page.getByRole('dialog', { name: 'Export' });
  await expect(
    exporting.getByRole('checkbox', { name: /^Include variable values/ }),
  ).not.toBeChecked();
  const downloading = page.waitForEvent('download');
  await exporting.getByRole('button', { name: 'Export', exact: true }).click();
  const download = await downloading;
  expect(download.suggestedFilename()).toBe('Round trip.zip');
  const archive = info.outputPath(download.suggestedFilename());
  await download.saveAs(archive);
  await page.getByRole('button', { name: 'Import' }).first().click();
  await page.locator('input[type="file"]:not([webkitdirectory])').setInputFiles(archive);
  await expect(report).toContainText(
    'Imported from ZIP. Requests: 5, folders: 1, environments: 1.',
  );
  await report.getByRole('button', { name: 'Close', exact: true }).click();
  await expect(page.locator('.collection', { hasText: 'Pet Store' })).toHaveCount(2);
});

test('an Insomnia collection is pasted and its requests are sent', async ({ page, nexo }) => {
  await nexo.signIn(page);
  await page.getByRole('button', { name: 'Import' }).first().click();
  await page
    .getByLabel('Import content')
    .fill(
      [
        'type: collection.insomnia.rest/5.0',
        'name: Insomnia E2E',
        'collection:',
        '  - url: "{{ _.baseUrl }}/insomnia"',
        '    name: Pasted from Insomnia',
        '    meta: {id: req_e2e}',
        '    method: GET',
        'environments:',
        '  name: Base Environment',
        `  data: {baseUrl: "${nexo.echo}"}`,
      ].join('\n'),
    );
  await page.getByRole('button', { name: 'Import', exact: true }).last().click();
  const dialog = page.getByRole('dialog', { name: 'Import report' });
  await expect(dialog).toContainText('Everything came as it was.');
  await dialog.getByRole('button', { name: 'Close', exact: true }).click();
  await page
    .locator('.collection', { hasText: 'Insomnia E2E' })
    .getByText('Pasted from Insomnia', { exact: true })
    .click();
  await expect(page.getByLabel('Request URL')).toHaveValue('{{baseUrl}}/insomnia');
  await page.getByRole('button', { name: 'Send' }).first().click();
  await expect(page.getByRole('status').filter({ hasText: '200' })).toBeVisible();
});
