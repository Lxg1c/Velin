English · [Русский](README.ru.md) · [Velin](../README.md)

# Sync one vault on your VPS

Velin encrypts the vault on each device. This service stores one copy at `/velin.bin`. It implements the GET and PUT operations used by [Velin's sync client](../core/src/sync.rs). Caddy handles HTTPS and authentication. The private Node.js service has no npm dependencies or published ports.

## Set up the server

Use a Linux VPS with [Docker Compose](https://docs.docker.com/compose/install/), OpenSSL and a local disk. Point a dedicated DNS name at the VPS. Allow TCP ports 80 and 443 for [Caddy's automatic HTTPS](https://caddyserver.com/docs/automatic-https). Keep port 8080 private.

Run these commands from the repository root on the VPS. The example assumes standard rootful Docker. Give UID 1000 write access to the data directory.

```sh
cd server
sudo install -d -m 700 -o 1000 -g 1000 data
docker run --rm -it caddy:2-alpine caddy hash-password --algorithm bcrypt
```

Enter a new random **server password** at the prompt. Save it separately from the master password. Copy the full [bcrypt hash](https://caddyserver.com/docs/caddyfile/directives/basic_auth) printed by Caddy. For a fresh installation, replace the domain and hash below. Keep the single quotes around the hash so [Compose preserves the dollar signs](https://docs.docker.com/compose/how-tos/environment-variables/variable-interpolation/).

```sh
umask 077
cat > .env <<'EOF'
VELIN_DOMAIN=vault.example.org
VELIN_PASSWORD_HASH='REPLACE_WITH_THE_COMPLETE_BCRYPT_HASH'
EOF
printf 'VELIN_PROXY_TOKEN=%s\n' "$(openssl rand -hex 32)" >> .env
docker compose up -d
docker compose ps
curl -sS -o /dev/null -w '%{http_code}\n' https://vault.example.org/velin.bin
```

Wait for the certificate. The unauthenticated request should return **401**. Keep `.env` and the output of `docker compose config` private. The random proxy token authenticates Caddy to the storage container. Only the server password goes into the WebDAV password field.

## Connect Velin

1. On the device with the vault, open **Settings → Your VPS or WebDAV**. Enter the full URL `https://vault.example.org/velin.bin`, username `velin` and the server password.
2. On another device, select **VPS / WebDAV** at first launch. Enter the same connection details and your master password. Only Velin on your device needs the master password.

## Backups and limits

- Copy `data/velin.bin` regularly to separate, versioned storage. Keep your master password safe. To restore, pause all clients, run `docker compose stop vault`, save the current file, then restore the chosen backup to `data/velin.bin` with owner `1000:1000` and mode `600`. Run `docker compose start vault`. Verify with a fresh client before reconnecting other devices, as they may merge newer edits.
- Use one storage container and a local filesystem. Each PUT requires `If-None-Match: *` for creation or the last strong ETag in `If-Match` for replacement. A stale write returns 412. Sync again. An interrupted write may leave `data/.velin.pending` and block writes with 503. Stop the service and preserve both files before moving the pending file out of `data/`. Restart after checking the last complete copy.
- The server checks the `VELIN001` header and 64-byte to 8 MiB size range. Only clients can verify the encrypted contents. Server operators can observe file size and timing, delete data or replay older copies. Anyone with the server password can replace the encrypted file. There is no built-in version history or rate limiter.

Run `node --test server.test.mjs` in this directory with Node.js 24.2+ to exercise the storage API on loopback with synthetic data. This does not test the live HTTPS proxy.
