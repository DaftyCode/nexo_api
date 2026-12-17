import { crc32, zipArchive } from './zip';

/** The files of an archive, read back from its central directory as a ZIP reader does. */
function read(archive: Uint8Array) {
  const view = new DataView(archive.buffer, archive.byteOffset, archive.byteLength);
  const end = archive.length - 22;
  expect(view.getUint32(end, true)).toBe(0x06054b50);
  const count = view.getUint16(end + 10, true);
  let at = view.getUint32(end + 16, true);
  expect(at + view.getUint32(end + 12, true)).toBe(end);
  const decoder = new TextDecoder();
  const files = [];
  for (let n = 0; n < count; n++) {
    expect(view.getUint32(at, true)).toBe(0x02014b50);
    const name = view.getUint16(at + 28, true);
    const local = view.getUint32(at + 42, true);
    expect(view.getUint32(local, true)).toBe(0x04034b50);
    const size = view.getUint32(local + 18, true);
    const start = local + 30 + view.getUint16(local + 26, true);
    const content = archive.subarray(start, start + size);
    expect(crc32(content)).toBe(view.getUint32(local + 14, true));
    files.push({
      path: decoder.decode(archive.subarray(at + 46, at + 46 + name)),
      content: decoder.decode(content),
      flags: view.getUint16(local + 6, true),
      method: view.getUint16(local + 8, true),
      time: view.getUint16(local + 10, true),
      day: view.getUint16(local + 12, true),
    });
    at += 46 + name;
  }
  return files;
}

describe('ZIP archives', () => {
  it('check each file with the CRC-32 every reader computes', () => {
    expect(crc32(new TextEncoder().encode('123456789'))).toBe(0xcbf43926);
    expect(crc32(new Uint8Array())).toBe(0);
  });

  it('keep each file whole, stored, with its UTF-8 name and the time it was made', () => {
    const date = new Date(2026, 11, 17, 19, 34, 51);
    const files = read(
      zipArchive(
        [
          { path: 'collections/Colección ñ.postman_collection.json', content: '{"a": "ü"}' },
          { path: 'globals.postman_globals.json', content: '' },
        ],
        date,
      ),
    );
    expect(files.map(({ path, content }) => ({ path, content }))).toEqual([
      { path: 'collections/Colección ñ.postman_collection.json', content: '{"a": "ü"}' },
      { path: 'globals.postman_globals.json', content: '' },
    ]);
    expect(files[0]).toMatchObject({
      flags: 0x0800,
      method: 0,
      time: (19 << 11) | (34 << 5) | 25,
      day: (46 << 9) | (12 << 5) | 17,
    });
  });

  it('date files before 1980 on its first day, and hold no more files than ZIP counts', () => {
    const [file] = read(zipArchive([{ path: 'a', content: 'b' }], new Date(1970, 0, 1)));
    expect(file.day).toBe((1 << 5) | 1);
    expect(read(zipArchive([]))).toEqual([]);
    const many = Array.from({ length: 65_536 }, () => ({ path: 'a', content: '' }));
    expect(() => zipArchive(many)).toThrow('A ZIP file can have at most 65535 files');
  });
});
