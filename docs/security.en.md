# Security and limitations

[Overview](../README.md) · [Native bridge](bridge.en.md) · [Russian guide](security.md)

Velin has not undergone an independent security audit or certification. Try it with fictional records before relying on it. Keep separate backups of your vault and a safe copy of the master password.

## What the vault file reveals

The local file starts with a 48-byte header. The first 8 bytes identify the format and version, followed by a random 16-byte salt and a 24-byte nonce. The encrypted payload ends with a 16-byte authentication tag. Authentication covers the header. Service names, account labels, field names and values, device keys and local sync settings are encrypted.

The implementation derives a 256-bit key using [Argon2id](https://www.rfc-editor.org/rfc/rfc9106.html#section-4) with 64 MiB of memory, three passes and four lanes. It uses [XChaCha20-Poly1305](https://docs.rs/chacha20poly1305/) with a fresh nonce for each snapshot. Local saves write an encrypted temporary file in the same directory, flush it and replace the old file.

File size and modification time remain visible. Anyone with a copy can try to guess the master password offline. Phone approval does not prevent this.

## Choosing a master password

Use a unique passphrase made of several randomly chosen words. Enter it twice. Keep a copy in a safe place away from the device. Velin does not store the master password in the vault file. This version cannot change or recover the password.

The optional **Password tips** panel checks the following on the device.

| Hint | What Velin checks |
| --- | --- |
| Length | At least 15 Unicode code points |
| Repetition | Three or more identical characters in a row |
| Predictable sequences | Runs of four digits, letters or adjacent keys along common English or Russian keyboard rows, in either direction |

[OWASP ASVS 5.0, section 6.2](https://github.com/OWASP/ASVS/blob/v5.0.0/5.0/en/0x15-V6-Authentication.md#v62-password-security) recommends 15 characters and rejects mandatory character classes. [ITU-T X.1283, section 6.3, item 5(c)](https://www.itu.int/rec/dologin_pub.asp?id=T-REC-X.1283-202409-I%21%21PDF-E&lang=e&type=items#page=11) discusses repetition and sequences as examples of predictable passwords. Velin defines its own pattern checks. The references open in the external browser using fixed URLs. No password data goes into those URLs. On Android, leaving the app clears unsaved input.

**Passing every check does not guarantee a strong password.** [NIST SP 800-63B-4, section 3.1.1](https://pages.nist.gov/800-63-4/sp800-63b.html) specifies a minimum length and checks against a blocklist for single-factor authentication. Velin treats length as advice and does not check breach databases. It accepts a matching pair of single-line passwords up to 4,096 UTF-8 bytes, excluding empty and whitespace-only input. Update older clients before using a shorter password. Version 0.1.0 cannot open a vault protected by fewer than 12 characters.

## Optional quick unlock

The master password continues to work independently. Quick unlock provides another way to open the vault and does not enforce two-factor authentication.

### Desktop sign-in methods

Enrollment requires an open vault and your master password. Enable only the methods you trust. A person who can use an enrolled method on that computer can open the vault. The master password still opens a copied vault by itself. Desktop enrollment records stay on the device and do not sync.

- **Windows Hello** uses the Microsoft Passport key storage provider. Velin asks for a non-exportable RSA key and uses OAEP with SHA-256 to protect the vault key. It checks the provider policy and tests decryption before saving the local binding in `windows-hello.v1`. Some Windows Hello providers do not support these operations. In that case enrollment fails.
- **Touch ID** in the downloaded DMG uses a temporary [Secure Enclave](https://developer.apple.com/documentation/security/protecting-keys-with-the-secure-enclave) key for this process. Quitting discards the binding. Builds provisioned with the required Keychain access can use a persistent item restricted to the enrolled biometric set.
- **YubiKey** requires a preconfigured [HMAC-SHA1 challenge-response slot](https://docs.yubico.com/software/yubikey/tools/ykman/OTP_Commands.html) and YubiKey Manager CLI. Use a dedicated slot with touch required. Connect one key and choose slot 1 or 2. Velin never programs a slot. It invokes `ykman otp calculate` with a random public challenge, derives a wrapping key from the response via HKDF-SHA256 and encrypts the vault key with ChaCha20-Poly1305. The local record is `yubikey.bin`. A copy of the response to that challenge can be reused. Protect the computer and the token. Disabling the feature cannot revoke copied records. The CLI must be installed under `Yubico\YubiKey Manager CLI` in Windows Program Files or as `/opt/homebrew/bin/ykman` or `/usr/local/bin/ykman` on macOS.

The selected idle timeout (1 to 480 minutes, default 5) is authenticated separately in `idle.bin`. Missing or invalid settings revert to five minutes. It measures inactivity in Velin. Sync does not extend it.

### On Android

On supported Android 11+ devices, [Android Keystore](https://developer.android.com/privacy-and-security/keystore) holds an AES-256 key. Velin uses it with GCM to encrypt the vault key. The app stores the IV, ciphertext and tag in `device.v1` in its private `no_backup` directory. [Each use](https://developer.android.com/identity/sign-in/biometric-auth#auth-per-use) requires a strong biometric or the device's screen lock credential. Android handles that prompt. Hardware support varies by device.

Anyone who can pass the system check can unlock the vault on that phone. Turning off quick unlock removes the Keystore key and the local record. Resetting the screen lock or reinstalling the app can invalidate the key. Uninstalling the app also deletes its local vault.

### Approving a desktop unlock

1. The owner of the unlocked host computer grants approval rights to one paired phone ID. Pairing for sync alone does not grant these rights.
2. The implementation uses [HKDF-SHA-256](https://www.rfc-editor.org/rfc/rfc5869.html) with distinct contexts to derive a channel key and a wrapping key from the 256-bit pairing secret. The second context includes the vault salt. The desktop stores the channel key and an encrypted copy of the vault key in `approval.bin`, beside `velin.bin`. It does not store the wrapping key in that file. Treat both files as sensitive.
3. A desktop unlock request opens a separate 90-second session on the host's TCP port. The QR code contains the version, local IPv4 address and 128 random bits. The Noise session key depends on the channel key and the full QR payload. Normal sync remains closed during this step.
4. The unlocked phone checks the address against the paired computer, displays it and requests Android authentication. Native code verifies that the protected key matches the current session. The phone sends the wrapping key over the authenticated channel. The master password stays on the device.
5. The host checks both files, the approved phone ID and the request lifetime. On success it closes the temporary session and resumes normal sync. Cancelling, locking or waiting for the timeout closes the request.

Only approve a request you just started on your own computer. Do not send screenshots of the QR code. Malware that captures the wrapping key in memory could reuse it with a copy of the corresponding file. Revoking the phone, disabling approval or stopping host sharing removes local approval data. Existing copies elsewhere remain.

### Android Autofill

The service offers a generic action for a focused field. Opening it starts a separate, time-limited picker. Check the recipient and the real browser address before approving a field. A displayed web domain is supplied by the recipient and can be misleading. The selected value goes to Android and the receiving app. [See the Android guide](../android/README.en.md#fill-a-field-from-the-keyboard).

## Local sync

Networking starts disabled. A sharing host listens on private IPv4 addresses on TCP port 47631 while the vault is unlocked. Virtual adapters and VPNs may also appear. Use a trusted network and keep this port closed to the internet.

1. Each invitation uses 16 random bytes, represented as 26 Base32 characters. The QR code includes the version, host address and invitation. Closing the code window, locking the vault or reaching five minutes cancels it.
2. Both devices use [Noise NNpsk0](https://noiseprotocol.org/noise.html) through [snow](https://docs.rs/snow/). The invitation uses SHA-256 of the random bytes as the preshared key. The public routing identifier is part of the handshake context and grants no access by itself.
3. The host sends an encrypted snapshot after verifying the invitation. Reading it requires the master password. To pair permanently, the client sends a vault-key-protected confirmation bound to the invitation and containing a separate random 256-bit device key.
4. Future connections use a unique key per client. The host supports up to 32 paired devices. The UI shows the first eight characters of each ID. Remove the old pairing when pairing the same device again.

Someone who uses an active invitation first may obtain an encrypted snapshot. Close the code after a failed attempt and request another one. Revoking a device stops future access through that pairing. It does not erase existing copies or change the master password.

## Changes and conflicts

An edit creates a random version ID and marks the known previous version as deleted. Sync combines records and removes versions explicitly marked as deleted. If two devices edit the same record offline, both new versions survive. Review both before deleting a copy. The list of deleted IDs contains no old secret values.

Network snapshots include vault records. Sync settings stay local. Optional WebDAV uses HTTPS, certificate validation, HTTP Basic authentication with an app password and conditional writes with strong ETags. Redirects are disabled. The provider can see the file size, timing, address and WebDAV account. Authenticated encryption detects damaged data, but the server could return an earlier valid version. The current rustls ring provider lacks post-quantum key exchange.

## Limits of protection

- **Desktop session.** A successful fill leaves the vault unlocked in memory for the next field. Anyone with access to the unlocked desktop can reopen it until it locks. The configured idle timer still runs while the picker is hidden. To lock immediately, choose **Lock** in the tray or menu bar, close the main window or dismiss the picker with Esc.
- **Compromised devices.** Malware in your session can record keystrokes, inspect memory or change the destination window. Lock the vault when you leave a device.
- **Quick fill.** Windows checks the process, thread, window title and Win32 control. macOS uses Accessibility. Verify the site and target field yourself. Quick fill rejects control characters and line breaks.
- **Clipboard.** Another app may read a value before Velin clears it. Clipboard history may retain earlier copies.
- **Memory.** The Rust core clears sensitive buffers where practical. Copies may remain in WebView, the JVM, OS memory, swap or crash dumps. Account labels are visible in the unlocked list.
- **CSV files.** Velin reads the file you select. It does not read browser profiles or delete the original export. Delete plaintext copies after checking the import.
- **Icons.** Each custom thumbnail stores 48 × 48 RGBA pixels, about 12 KiB, and syncs with its entry. The original path and metadata stay out of the vault. Update all clients to at least 0.1.1 before adding icons.
- **Size limits.** The vault holds up to 8 MiB. Service names, account labels and field labels each allow up to 128 characters. A field value allows up to 8,192 characters. There is no separate count limit on fields or entries.

## Restore a backup

Quit Velin. Preserve the current file separately before placing a local backup in the [desktop vault directory](../README.md#back-up-your-vault). Open it offline first. A local backup can restore earlier device pairings. Check the device list before enabling sync again. To open a WebDAV snapshot, use **WebDAV** in the app.

## App updates

By default, the app checks the public GitHub Releases API for Lxg1c/Velin at startup and roughly every 12 hours while in use. A failed automatic check has a one-hour retry delay. GitHub and its download service see standard connection metadata including the IP address and requested files. The updater sends no vault information, credentials or device identifiers. It runs separately from vault operations. Disable automatic checks in **Settings → Updates** on each device. A manual check also downloads a newer package.

The updater accepts numeric `vX.Y.Z` release tags, including published prereleases. It verifies an RSA-PSS/SHA-256 signature over the product, version and exact checksums using the [pinned public key](../core/src/update-key.txt). It downloads only the package for this platform over HTTPS and checks the file against the signed digest. Before installation it verifies the signature, version and package again. An unsigned, modified or older build cannot be installed by this flow. The update signature is separate from Windows publisher signing, Apple notarization and Android APK signing.

Installation needs an explicit action from an unlocked window. Windows updates the default per-user installation. Portable copies require manual installation. Android also checks the app identity and version and requires approval in the system installer. macOS opens the verified disk image for manual replacement. A compromised device or signing machine is outside this protection.
