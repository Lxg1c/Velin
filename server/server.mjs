import { createHash, timingSafeEqual } from 'node:crypto';
import { createServer } from 'node:http';
import * as fs from 'node:fs';
import { join } from 'node:path';

const limit = 8 * 1024 * 1024;
const magic = Buffer.from('VELIN001');
const valid = bytes => bytes.length >= 8 + 16 + 24 + 16 && bytes.length <= limit
  && bytes.subarray(0, 8).equals(magic);
const etag = bytes => '"' + createHash('sha256').update(bytes).digest('hex') + '"';

function current(path) {
  try {
    if (fs.statSync(path).size > limit) throw new Error('Invalid vault size');
    const bytes = fs.readFileSync(path);
    if (!valid(bytes)) throw new Error('Invalid vault format');
    return bytes;
  } catch (error) {
    if (error.code === 'ENOENT') return null;
    throw error;
  }
}

// The exclusive staging file doubles as a writer lock. Check the latest ETag
// after the entire request arrives, inside the lock. GET sees either whole file.
function commit(dir, path, bytes, expected) {
  const pending = join(dir, '.velin.pending');
  const fd = fs.openSync(pending, 'wx', 0o600);
  let published = false;
  try {
    const before = current(path);
    if ((before ? etag(before) : null) !== expected) return 412;
    fs.writeFileSync(fd, bytes);
    fs.fsyncSync(fd);
    fs.renameSync(pending, path);
    published = true;
    if (process.platform !== 'win32') {
      const directory = fs.openSync(dir, 'r');
      try { fs.fsyncSync(directory); } finally { fs.closeSync(directory); }
    }
    return before ? 204 : 201;
  } finally {
    fs.closeSync(fd);
    if (!published) fs.unlinkSync(pending);
  }
}

export function createVaultServer(dir, token) {
  if (!/^[a-f0-9]{64}$/.test(token ?? '')) throw new Error('Invalid VELIN_PROXY_TOKEN');
  fs.accessSync(dir, fs.constants.R_OK | fs.constants.W_OK);
  const secret = Buffer.from(token);
  const path = join(dir, 'velin.bin');
  const server = createServer({ headersTimeout: 10000, requestTimeout: 15000 }, async (req, res) => {
    res.setHeader('Cache-Control', 'no-store');
    const end = status => res.writeHead(status).end();
    try {
      const h = req.headers;
      const proof = Buffer.from(h['x-velin-proxy'] ?? '');
      if (h['x-velin-user'] !== 'velin' || proof.length !== secret.length
          || !timingSafeEqual(secret, proof) || h.authorization !== undefined) return end(403);
      if (req.url !== '/velin.bin') return end(404);
      if (req.method === 'GET') {
        const bytes = current(path);
        if (!bytes) return end(404);
        return res.writeHead(200, {
          'Content-Type': 'application/octet-stream',
          'Content-Length': bytes.length,
          ETag: etag(bytes),
        }).end(bytes);
      }
      if (req.method !== 'PUT') return res.writeHead(405, { Allow: 'GET, PUT' }).end();

      const match = h['if-match'];
      const create = h['if-none-match'];
      if (match === undefined && create === undefined) return end(428);
      if (create !== undefined ? create !== '*' || match !== undefined
          : !/^"[a-f0-9]{64}"$/.test(match)) return end(412);
      if (h['content-type'] !== 'application/octet-stream' || h['content-encoding']) return end(415);
      if (h['content-range']) return end(400);
      if (h['content-length'] === undefined) return end(411);
      const length = Number(h['content-length']);
      if (length > limit) return end(413);
      const bytes = Buffer.alloc(length);
      let offset = 0;
      for await (const chunk of req) {
        offset += chunk.copy(bytes, offset);
      }
      if (offset !== length || !valid(bytes)) return end(400);
      const status = commit(dir, path, bytes, match ?? null);
      if (status !== 412) res.setHeader('ETag', etag(bytes));
      return end(status);
    } catch {
      if (!res.headersSent) end(503);
    }
  });
  server.maxConnections = 12;
  return server;
}

if (import.meta.main) {
  createVaultServer('/data', process.env.VELIN_PROXY_TOKEN).listen(8080, '0.0.0.0');
}
