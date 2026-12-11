// A MongoDB server played on loopback for what no container can show (MONGODB-OIDC needs
// MongoDB Enterprise or Atlas): the wire protocol (OP_MSG) and the BSON a client sends,
// with every command answered by `handle(command, connection)`.
import net from 'node:net';

/** BSON of a plain object: strings, numbers, booleans, dates, buffers, arrays, objects. */
export function encode(document) {
  const parts = [];
  for (const [key, value] of Object.entries(document)) {
    if (value === undefined) continue;
    let type;
    let body;
    if (typeof value === 'string') {
      const text = Buffer.from(value, 'utf8');
      body = Buffer.alloc(text.length + 5);
      body.writeInt32LE(text.length + 1);
      text.copy(body, 4);
      type = 0x02;
    } else if (typeof value === 'boolean') {
      [type, body] = [0x08, Buffer.from([value ? 1 : 0])];
    } else if (typeof value === 'number' && Number.isInteger(value) && Math.abs(value) < 2 ** 31) {
      body = Buffer.alloc(4);
      body.writeInt32LE(value);
      type = 0x10;
    } else if (typeof value === 'number') {
      body = Buffer.alloc(8);
      body.writeDoubleLE(value);
      type = 0x01;
    } else if (value instanceof Date) {
      body = Buffer.alloc(8);
      body.writeBigInt64LE(BigInt(value.getTime()));
      type = 0x09;
    } else if (Buffer.isBuffer(value)) {
      body = Buffer.alloc(value.length + 5);
      body.writeInt32LE(value.length);
      value.copy(body, 5);
      type = 0x05;
    } else if (Array.isArray(value)) {
      body = encode(Object.fromEntries(value.map((item, index) => [String(index), item])));
      type = 0x04;
    } else if (value === null) {
      [type, body] = [0x0a, Buffer.alloc(0)];
    } else {
      [type, body] = [0x03, encode(value)];
    }
    parts.push(Buffer.from([type]), Buffer.from(`${key}\0`, 'utf8'), body);
  }
  const content = Buffer.concat(parts);
  const document_ = Buffer.alloc(content.length + 5);
  document_.writeInt32LE(document_.length);
  content.copy(document_, 4);
  return document_;
}

/** The BSON document at `offset`, with the types a client sends. */
export function decode(buffer, offset = 0) {
  const end = offset + buffer.readInt32LE(offset) - 1;
  const document = {};
  let at = offset + 4;
  while (at < end) {
    const type = buffer[at++];
    const zero = buffer.indexOf(0, at);
    const key = buffer.toString('utf8', at, zero);
    at = zero + 1;
    const length = () => buffer.readInt32LE(at);
    switch (type) {
      case 0x01:
        document[key] = buffer.readDoubleLE(at);
        at += 8;
        break;
      case 0x02:
      case 0x0d:
      case 0x0e:
        document[key] = buffer.toString('utf8', at + 4, at + 3 + length());
        at += 4 + length();
        break;
      case 0x03:
      case 0x04: {
        const inner = decode(buffer, at);
        document[key] = type === 0x04 ? Object.values(inner) : inner;
        at += length();
        break;
      }
      case 0x05:
        document[key] = Buffer.from(buffer.subarray(at + 5, at + 5 + length()));
        at += 5 + length();
        break;
      case 0x07:
        document[key] = buffer.toString('hex', at, at + 12);
        at += 12;
        break;
      case 0x08:
        document[key] = buffer[at++] === 1;
        break;
      case 0x09:
      case 0x11:
      case 0x12:
        document[key] = buffer.readBigInt64LE(at);
        at += 8;
        break;
      case 0x10:
        document[key] = buffer.readInt32LE(at);
        at += 4;
        break;
      case 0x13:
        document[key] = null;
        at += 16;
        break;
      case 0x06:
      case 0x0a:
      case 0x7f:
      case 0xff:
        document[key] = null;
        break;
      default:
        throw new Error(`BSON type ${type} is not read by this fixture`);
    }
  }
  return document;
}

/** What a server says of itself, as MongoDB 7.0 does. */
export const hello = () => ({
  helloOk: true,
  ismaster: true,
  isWritablePrimary: true,
  maxBsonObjectSize: 16 * 1024 * 1024,
  maxMessageSizeBytes: 48_000_000,
  maxWriteBatchSize: 100_000,
  localTime: new Date(),
  logicalSessionTimeoutMinutes: 30,
  connectionId: 1,
  minWireVersion: 0,
  maxWireVersion: 21,
  readOnly: false,
  ok: 1,
});

/** A command error, as the server sends it. */
export const failure = (code, codeName, errmsg) => ({ ok: 0, code, codeName, errmsg });

/**
 * A server on a free loopback port. `handle(command, connection)` answers each command;
 * `connection` is an object kept for the socket, for what a connection remembers.
 */
export async function fakeMongo(handle) {
  const sockets = new Set();
  let replies = 0;
  const server = net.createServer((socket) => {
    sockets.add(socket);
    socket.on('close', () => sockets.delete(socket));
    socket.on('error', () => {});
    const connection = {};
    let pending = Buffer.alloc(0);
    socket.on('data', (chunk) => {
      pending = Buffer.concat([pending, chunk]);
      while (pending.length >= 4 && pending.length >= pending.readInt32LE(0)) {
        const message = pending.subarray(0, pending.readInt32LE(0));
        pending = pending.subarray(message.length);
        // OP_MSG (2013) whose first section is the command document (kind 0).
        if (message.readInt32LE(12) !== 2013 || message[20] !== 0) return socket.destroy();
        const reply = encode(handle(decode(message, 21), connection));
        const header = Buffer.alloc(21);
        header.writeInt32LE(header.length + reply.length, 0);
        header.writeInt32LE(++replies, 4);
        header.writeInt32LE(message.readInt32LE(4), 8);
        header.writeInt32LE(2013, 12);
        socket.write(Buffer.concat([header, reply]));
      }
    });
  });
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  return {
    port: server.address().port,
    close: () =>
      new Promise((done) => {
        for (const socket of sockets) socket.destroy();
        server.close(done);
      }),
  };
}
