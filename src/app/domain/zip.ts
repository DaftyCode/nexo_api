/**
 * ZIP archives written without compression (the "stored" method), which every tool opens:
 * the file of a workspace export. Names are UTF-8 (bit 11 of the general purpose flags).
 * Without ZIP64, an archive holds at most 65 535 files and 4 GB, far more than a workspace.
 */

/** A file of an archive: its path inside it, with `/` between folders, and its text. */
export interface ArchiveFile {
  path: string;
  content: string;
}

const MAX_FILES = 0xffff;

const CRC_TABLE = (() => {
  const table = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c >>> 0;
  }
  return table;
})();

/** The CRC-32 of some bytes, as ZIP checks each file. */
export function crc32(bytes: Uint8Array): number {
  let crc = 0xffffffff;
  for (const byte of bytes) crc = CRC_TABLE[(crc ^ byte) & 0xff] ^ (crc >>> 8);
  return (crc ^ 0xffffffff) >>> 0;
}

/** The MS-DOS time and date of a moment, as ZIP keeps them: local, in steps of 2 seconds. */
function dosTime(date: Date): [time: number, day: number] {
  const year = Math.min(Math.max(date.getFullYear(), 1980), 2107);
  return [
    (date.getHours() << 11) | (date.getMinutes() << 5) | (date.getSeconds() >> 1),
    ((year - 1980) << 9) | ((date.getMonth() + 1) << 5) | date.getDate(),
  ];
}

/** A header: its little-endian fields of 2 or 4 bytes, then the name. */
function record(fields: readonly [size: 2 | 4, value: number][], name: Uint8Array) {
  const length = fields.reduce((total, [size]) => total + size, 0);
  const bytes = new Uint8Array(length + name.length);
  const view = new DataView(bytes.buffer);
  let at = 0;
  for (const [size, value] of fields) {
    if (size === 2) view.setUint16(at, value, true);
    else view.setUint32(at, value, true);
    at += size;
  }
  bytes.set(name, length);
  return bytes;
}

/** The archive of these files, dated `date`. */
export function zipArchive(
  files: readonly ArchiveFile[],
  date = new Date(),
): Uint8Array<ArrayBuffer> {
  if (files.length > MAX_FILES) throw new Error('A ZIP file can have at most 65535 files');
  const encoder = new TextEncoder();
  const [time, day] = dosTime(date);
  const parts: Uint8Array[] = [];
  const central: Uint8Array[] = [];
  let offset = 0;
  for (const file of files) {
    const name = encoder.encode(file.path);
    const data = encoder.encode(file.content);
    const crc = crc32(data);
    const shared: [2 | 4, number][] = [
      [2, 0x0800],
      [2, 0],
      [2, time],
      [2, day],
      [4, crc],
      [4, data.length],
      [4, data.length],
      [2, name.length],
      [2, 0],
    ];
    const local = record([[4, 0x04034b50], [2, 20], ...shared], name);
    central.push(
      record(
        [[4, 0x02014b50], [2, 20], [2, 20], ...shared, [2, 0], [2, 0], [2, 0], [4, 0], [4, offset]],
        name,
      ),
    );
    parts.push(local, data);
    offset += local.length + data.length;
  }
  const size = central.reduce((total, entry) => total + entry.length, 0);
  const end = record(
    [
      [4, 0x06054b50],
      [2, 0],
      [2, 0],
      [2, files.length],
      [2, files.length],
      [4, size],
      [4, offset],
      [2, 0],
    ],
    new Uint8Array(),
  );
  const archive = new Uint8Array(offset + size + end.length);
  let at = 0;
  for (const part of [...parts, ...central, end]) {
    archive.set(part, at);
    at += part.length;
  }
  return archive;
}
