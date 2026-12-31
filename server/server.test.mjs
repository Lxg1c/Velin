import assert from 'node:assert/strict';
import { randomBytes } from 'node:crypto';
import { once } from 'node:events';
import * as fs from 'node:fs';
import { request } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { createVaultServer } from './server.mjs';

// Synthetic envelopes, never a user's vault.
function envelope(length = 128, prefix = 'VELIN001') {
  const bytes = randomBytes(length);
  bytes.write(prefix);
  return bytes;
}

async function fixture(t) {
  const dir = fs.mkdtempSync(join(tmpdir(), 'velin-api-'));
  const token = randomBytes(32).toString('hex');
  const auth = { 'X-Velin-User': 'velin', 'X-Velin-Proxy': token };
  const server = createVaultServer(dir, token);
  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  t.after(async () => {
    await new Promise(resolve => server.close(resolve));
    fs.rmSync(dir, { recursive: true, force: true });
  });
  const url = 'http://127.0.0.1:' + server.address().port + '/velin.bin';
  const get = () => fetch(url, { headers: auth });
  const put = (body, conditions = {}) => fetch(url, {
    method: 'PUT', body, headers: { ...auth, 'Content-Type': 'application/octet-stream', ...conditions },
  });
  return { dir, auth, url, get, put };
}

const create = { 'If-None-Match': '*' };
const match = etag => ({ 'If-Match': etag });

test('only the authenticated proxy may reach the single endpoint', async t => {
  const { dir, url, auth, get } = await fixture(t);
  assert.throws(() => createVaultServer(dir, ''));
  for (const headers of [{}, { 'X-Velin-User': 'velin' },
    { ...auth, 'X-Velin-User': 'someone' }, { ...auth, 'X-Velin-Proxy': 'a'.repeat(64) },
    { ...auth, Authorization: 'Basic test' }]) {
    assert.equal((await fetch(url, { headers })).status, 403);
  }
  assert.equal((await fetch(url + '?x', { headers: auth })).status, 404);
  assert.equal((await fetch(url, { headers: auth, method: 'DELETE' })).status, 405);
  assert.equal((await get()).status, 404);
});

test('only one concurrent create or replacement wins, never a stale write', async t => {
  const { put, get, dir } = await fixture(t);
  let condition = create;
  for (const success of [201, 204]) {
    const bodies = [envelope(), envelope()];
    const results = await Promise.all(bodies.map(body => put(body, condition)));
    assert.deepEqual(results.map(r => r.status).sort(), [success, 412]);
    const winner = results.findIndex(r => r.status === success);
    const response = await get();
    const tag = response.headers.get('etag');
    assert.match(tag, /^"[0-9a-f]{64}"$/);
    assert.equal(tag, results[winner].headers.get('etag'));
    assert.equal(response.headers.get('cache-control'), 'no-store');
    assert.deepEqual(Buffer.from(await response.arrayBuffer()), bodies[winner]);
    assert.equal((await put(envelope(), condition)).status, 412);
    condition = match(tag);
  }
  assert.deepEqual(fs.readdirSync(dir), ['velin.bin']);
});

test('a late upload cannot overwrite a change made during transmission', async t => {
  const { auth, url, get, put } = await fixture(t);
  const first = await put(envelope(), create);
  const condition = match(first.headers.get('etag'));
  const delayed = envelope();
  const upload = request(url, { method: 'PUT', headers: {
    ...auth, ...condition, 'Content-Type': 'application/octet-stream', 'Content-Length': delayed.length,
  } });
  const response = once(upload, 'response');
  upload.write(delayed.subarray(0, 64));
  const newer = envelope();
  assert.equal((await put(newer, condition)).status, 204);
  upload.end(delayed.subarray(64));
  const [rejected] = await response;
  rejected.resume();
  assert.equal(rejected.statusCode, 412);
  assert.deepEqual(Buffer.from(await (await get()).arrayBuffer()), newer);
});

test('size, format and preconditions are enforced without damaging the last copy', async t => {
  const { get, put, dir } = await fixture(t);
  const size = 8 * 1024 * 1024;
  assert.equal((await put(envelope())).status, 428);
  assert.equal((await put(envelope(63), create)).status, 400);
  assert.equal((await put(envelope(128, 'VLOCAL01'), create)).status, 400);
  assert.equal((await put(envelope(), { ...create, 'Content-Type': 'text/plain' })).status, 415);
  assert.equal((await put(envelope(size + 1), create)).status, 413);
  assert.equal((await get()).status, 404);
  const bytes = envelope(size);
  const tag = (await put(bytes, create)).headers.get('etag');
  assert.ok(tag);
  for (const condition of [match('*'), match('W/' + tag), match(tag + ', ' + tag),
    { ...match(tag), ...create }, { 'If-None-Match': tag }]) {
    assert.equal((await put(envelope(), condition)).status, 412);
  }
  fs.writeFileSync(join(dir, '.velin.pending'), 'interrupted write');
  assert.equal((await put(envelope(), match(tag))).status, 503);
  assert.deepEqual(Buffer.from(await (await get()).arrayBuffer()), bytes);
});
