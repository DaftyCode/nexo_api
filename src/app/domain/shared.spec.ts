import { CollectionItem } from './models';
import { driveLink, isSharedFile, itemAt, pathOf, sharedFileName, sharedPath } from './shared';

describe('the collections shared by the team', () => {
  it('names the file of a collection and keeps to its extension', () => {
    expect(sharedFileName('Shop: API / v2?')).toBe('Shop API  v2.nexo-collection');
    expect(sharedFileName(' \u0001 ')).toBe('Collection.nexo-collection');
    expect(isSharedFile('D:/Drive/Shop.NEXO-COLLECTION ')).toBe(true);
    expect(isSharedFile('D:/Drive/notes.txt')).toBe(false);
    expect(sharedPath(' D:/Drive/Shop ')).toBe('D:/Drive/Shop.nexo-collection');
    expect(sharedPath('D:/Drive/Shop.nexo-collection')).toBe('D:/Drive/Shop.nexo-collection');
    expect(sharedPath('  ')).toBe('');
  });

  it('finds an item by its place and its place by its id', () => {
    const items: CollectionItem[] = [
      { id: 'a', name: 'a', request: {} },
      { id: 'f', name: 'f', item: [{ id: 'b', name: 'b', request: {} }] },
    ];
    expect(itemAt(items, [1, 0])?.id).toBe('b');
    expect(itemAt(items, [])).toBeUndefined();
    expect(itemAt(items, [5, 0])).toBeUndefined();
    expect(pathOf(items, 'b')).toEqual([1, 0]);
    expect(pathOf(items, 'a')).toEqual([0]);
    expect(pathOf(items, 'none')).toBeUndefined();
    expect(pathOf(undefined, 'a')).toBeUndefined();
  });

  it('reads the links of Google Drive as the backend does', () => {
    const id = '1ELSk6NQsZOe9nYCytcpLYhnL5MxAr2qD';
    const file = { target: 'file', id };
    const folder = { target: 'folder', id };
    expect(driveLink(` https://drive.google.com/file/d/${id}/view?usp=drive_link `)).toEqual(file);
    expect(driveLink(`https://drive.google.com/drive/folders/${id}?usp=sharing`)).toEqual(folder);
    expect(driveLink(`https://drive.google.com/drive/u/1/folders/${id}`)).toEqual(folder);
    expect(driveLink(`http://DRIVE.google.com/open?id=${id}`)).toEqual(file);
    expect(driveLink(`https://drive.google.com/uc?id=${id}&export=download`)).toEqual(file);
    expect(driveLink(`https://docs.google.com/file/d/${id}/view`)).toBeUndefined();
    expect(driveLink(`ftp://drive.google.com/file/d/${id}`)).toBeUndefined();
    expect(driveLink('https://drive.google.com/file/d/short/view')).toBeUndefined();
    expect(driveLink('https://drive.google.com/file/d')).toBeUndefined();
    expect(driveLink('https://drive.google.com/drive/folders')).toBeUndefined();
    expect(driveLink('https://drive.google.com/open')).toBeUndefined();
    expect(driveLink(`https://drive.google.com/drive/my-drive`)).toBeUndefined();
    expect(driveLink('not a link')).toBeUndefined();
  });
});
