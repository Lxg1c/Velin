English · [Russian](README.ru.md)

<p align="center"><img src="docs/banner-en.png" width="100%" alt="Velin. Your passwords on your devices."></p>

<p align="center"><b>A local password manager built in Rust</b><br>Keep your vault on your devices. Pair them over Wi-Fi. Fill one field at a time.</p>

<p align="center">
  <a href="https://github.com/Lxg1c/Velin/releases/download/v0.1.11/Velin-Setup-x64.exe"><img src="docs/windows.svg" width="31%" alt="Download the Windows x64 installer"></a>
  <a href="https://github.com/Lxg1c/Velin/releases/download/v0.1.11/Velin-Android.apk"><img src="docs/android.svg" width="31%" alt="Download the Android APK"></a>
  <a href="https://github.com/Lxg1c/Velin/releases/download/v0.1.11/Velin-macOS-universal.dmg"><img src="docs/macos.svg" width="31%" alt="Download the macOS disk image for Apple silicon and Intel"></a>
</p>

<p align="center"><a href="https://github.com/Lxg1c/Velin/releases/tag/v0.1.11">Version 0.1.11</a>　·　<a href="https://github.com/Lxg1c/Velin/releases/download/v0.1.11/SHA256SUMS.txt">SHA-256 checksums</a>　·　<a href="docs/security.en.md">Security</a>　·　<a href="docs/build.en.md">Build from source</a></p>

<p align="center"><a href="#create-your-vault">First launch</a>　·　<a href="#quick-fill">Quick fill</a>　·　<a href="#sync-over-wi-fi">Wi-Fi sync</a>　·　<a href="#import-from-a-browser">Import</a>　·　<a href="#back-up-your-vault">Backups</a></p>

> [!IMPORTANT]
> Velin has not undergone an independent security audit. Try it with fictional data first. Keep a separate, secure copy of essential passwords and recovery codes.

<details>
<summary><b>Installation and system requirements</b></summary>

| Platform | Installation |
| --- | --- |
| [Windows x64](https://github.com/Lxg1c/Velin/releases/download/v0.1.11/Velin-Setup-x64.exe) | Quit Velin from the system tray before updating. Run the installer and open Velin from the Start menu. Requires [WebView2](https://developer.microsoft.com/en-us/microsoft-edge/webview2/). The installer has no publisher signature. |
| [Android 8+](https://github.com/Lxg1c/Velin/releases/download/v0.1.11/Velin-Android.apk) | Open the APK on an ARM64 or x86-64 device with a current Android System WebView. Install updates over the existing app to preserve the local vault. [Android guide](android/README.en.md) |
| [macOS 12+](https://github.com/Lxg1c/Velin/releases/download/v0.1.11/Velin-macOS-universal.dmg) | Drag Velin into Applications. The universal build supports Apple silicon and Intel. It has an ad hoc signature and has not been tested on a Mac. macOS may block it because it lacks Developer ID signing and notarization. |

Download files from [GitHub Releases](https://github.com/Lxg1c/Velin/releases) and compare the SHA-256 digest of each download with the checksums for that version.

</details>

## App updates

Starting with 0.1.11, Velin checks GitHub Releases when you open the app and about every 12 hours during use. It downloads newer builds for your platform and [verifies the release signature and package](docs/security.en.md#app-updates). GitHub receives the request from your IP address. No vault contents or account details are sent. Turn this off or check manually in **Settings → Updates**.

When **Update** appears, open it and confirm installation. Windows restarts Velin. On Android, approve the system installer. On macOS, drag the app from the verified disk image into Applications. Versions before 0.1.11 need one manual update.

## Create your vault

**On your first device**, choose a unique master password and type it in both fields. Each eye button shows only its own field. Open **Password tips** for local feedback on length, repeated characters and predictable sequences. These suggestions are optional.

**Keep the master password somewhere safe.** You need it to connect another device or open a backup. This version cannot change or reset it.

<p align="center"><img src="docs/master-en.gif" width="370" alt="Entering a master password, expanding the optional tips and confirming the password"></p>

<p align="center"><sub>This guide and its demos use English labels. The installed app currently displays Russian. <a href="README.ru.md">See the original labels</a>.</sub></p>

**Already have a vault?** Select **Wi-Fi** to [pair with your first device](#sync-over-wi-fi) or **VPS / WebDAV** to open an existing remote file. Creating two vaults with the same password leaves them independent.

## Save several accounts for one service

Select **Add service** to save your first account. The list and search box appear once you save it. Use **+** beside **Services** for more accounts. Labels like **Personal** and **Work** help you find the right Steam login.

On desktop, the main window starts at 920 × 720 when space allows. Velin remembers its size and maximized state on this device. Unlock and Quick fill use their own compact windows.

![Two Steam accounts with independent labels and custom fields](docs/vault-en.png)

- Start with email and password, rename or remove either field, and add usernames, PINs or recovery codes. Choose which values to hide. The dice button generates a 24-character password for a service.
- Store at least one populated field per entry. You can add as many fields and accounts as fit in the 8 MiB vault.
- Optionally choose a local PNG, JPEG or WebP up to 4 MiB. Velin stores a 48 × 48 thumbnail inside the encrypted entry. It never requests a logo from the website.

## Quick fill

1. Check the destination website or app and focus the field you want to fill.
2. Press <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>Space</kbd> on Windows or <kbd>⌘</kbd> + <kbd>Shift</kbd> + <kbd>Space</kbd> on Mac. Unlock Velin if prompted.
3. Search for a service. Use the arrow keys and <kbd>Enter</kbd> to choose an account and then a field. Press <kbd>Esc</kbd> to cancel.

![Searching for Steam and filling its password field](docs/quick-en.gif)

**Filling both email and password?** Fill the email, focus the password field, then press the shortcut again. The vault stays unlocked after a successful fill and locks after five minutes of inactivity by default. Anyone using your unlocked desktop during that time can access it. Choose **Lock** from the tray or menu bar before stepping away.

Change the shortcut under **Settings → Quick fill**. On macOS, grant Accessibility access. Velin types the selected value and leaves submission to you. It may cancel if focus changes. It cannot verify the website's domain or the exact field inside a browser tab.

**Android** · Select **Settings → Android Autofill**, choose Velin in Android and focus a sign-in field. Tap the Velin suggestion, check the destination, unlock and pick an account and a field. Compatible Android 11+ keyboards can show the action above the keys. Other apps may show a system menu. [Setup and limitations](android/README.en.md#fill-a-field-from-the-keyboard)

## Unlock without retyping the master password

Open the vault with your master password first. In **Settings → Sign-in methods** on desktop, enable one of the methods available on your device.

| Device | Quick unlock |
| --- | --- |
| Windows | Windows Hello face, fingerprint or PIN on supported systems. Enrollment checks that the Windows key provider can protect the vault key. |
| Mac | Touch ID on a supported Mac. In the downloadable DMG, enable it again after quitting the app. |
| Windows or Mac | A [YubiKey with a configured HMAC-SHA1 slot](docs/security.en.md#desktop-sign-in-methods) or [approval from your paired phone](#approve-a-desktop-unlock-from-your-phone). |
| Android 11+ | After you enter your master password, tap **Enable** and confirm with a strong biometric or your screen lock. |

If system unlock is enabled, opening a locked vault prompts you once through Android, Windows Hello or Touch ID. Cancel to use your master password or retry with the button. A manual lock or idle timeout leaves the vault closed. Choose a YubiKey or phone sign-in explicitly to start that flow.

On Android, tap **Later** to see the offer the next time you sign in with your master password. To hide it on this phone, check **Don’t ask again** and tap **Close**. You can always enable quick unlock in **Settings → Fingerprint or screen lock**.

**Settings → Auto-lock** sets the idle time on this device from one minute to eight hours. A longer interval leaves records accessible for longer. Lock the vault manually before stepping away. Keep your master password safe for new devices and recovery. Each enabled method can open the vault independently.
To run your own endpoint, follow the [VPS setup guide](server/README.md). A single server holds one encrypted snapshot. Local use works offline with no server account.


## Sync over Wi-Fi

Choose one device as the host. A desktop on Ethernet and a phone on Wi-Fi can pair through the same trusted router. No cloud account is required.

1. On the host, open **Settings → Share over Wi-Fi → Show code**. If several addresses appear, select the one on your home network.
2. On the new phone, choose **Wi-Fi → Scan QR code**. You can also enter the address and one-time code manually on any device.
3. Enter your master password on the new device and choose **Connect**. Check that the device ID matches the one listed on the host.

![Pairing an Android phone with a desktop using a sample QR code](docs/pair-en.gif)

**The pairing code lasts five minutes.** It contains no master password, but anyone with a valid code could request an encrypted copy of your vault. Keep the code private and request a new one for each attempt.

Edits save locally straight away. Keep Velin unlocked on both devices and in the foreground on the phone. Clients sync on unlock, after edits and roughly once a minute. Two clients need access to the host to exchange changes. If you edit an entry on both devices while offline, review both versions before deleting either one.

### Approve a desktop unlock from your phone

Update all devices to 0.1.1 or later before enabling phone approval or saving custom icons. Older versions cannot read the extra fields.

1. On a paired Android 11+ device with a secure screen lock, open **Settings → Fingerprint or screen lock → Enable quick unlock** and confirm the system prompt.
2. On the desktop host, find the phone's ID under **Settings → Connected devices** and allow phone unlock. Only one phone can hold this permission at a time.
3. On the desktop lock screen, select **Unlock with phone**. This creates a separate **90-second unlock code**.
4. Open Velin on the phone, choose **Settings → Approve desktop unlock**, scan the QR code, verify the host address and authenticate with Android.

![A desktop unlock request and the corresponding approval action on the paired phone](docs/approval-en.png)

Only approve requests you just started on your own computer. Both devices must be on the same trusted network. You can turn off phone unlock in the host's settings and keep sync enabled.

<details>
<summary><b>Who can unlock the vault on Android?</b></summary>

[Android Keystore](https://developer.android.com/identity/sign-in/biometric-auth#auth-per-use) requires authentication on each use of the device key. Anyone who can pass the system check with a strong biometric, PIN, pattern or password can open Velin on that phone. A screen lock reset, loss of the device key or reinstalling the app can leave quick unlock unavailable. Uninstalling the app also deletes its local vault.

</details>

<details>
<summary><b>Connection problems or a lost device</b></summary>

- Check the host address. Guest Wi-Fi often isolates devices. Velin uses a private IPv4 address and TCP port 47631. Keep this port closed to the internet.
- If the host's address changes, lock and reopen the host vault. Verify the client still has its local copy, disconnect it in Settings and pair it again.
- If a phone goes missing, select **Revoke** beside its ID on the host. This stops future sync. Previously saved data stays on the phone. Change any service passwords that may have been exposed.

</details>

<details>
<summary><b>Sync across networks with WebDAV</b></summary>

On the first device, supply a direct HTTPS URL for a new file in an existing folder, your login and an app password. On the next device, choose **WebDAV** and enter the same settings and master password. The server must support strong ETags and conditional writes. Disconnect the current sync mode before switching. Phone approval requires local pairing.

</details>

## Import from a browser

Export your saved logins to CSV with the tools built into [Google Password Manager in Chrome](https://support.google.com/chrome/answer/13068232?hl=en) or [Firefox](https://support.mozilla.org/en-US/kb/export-login-data-firefox).

In Velin, open **Settings → Import passwords from CSV → Choose file**. Filter by service, login or website. Select individual rows or use **Select all**, then choose **Import**. Velin skips exact duplicates and keeps entries with different passwords separate.

![Reviewing a CSV export and selecting only the accounts to import](docs/import-en.gif)

> [!WARNING]
> The CSV contains plaintext passwords. Keep it out of chats, cloud storage and source control. After checking your imported entries, delete the file and any copies.

Velin accepts compatible UTF-8 exports from Chrome, Edge, Firefox, Safari and other managers. Use commas, semicolons or tabs as separators. Each file can contain up to 5,000 rows and be up to 4 MiB. CSV import does not transfer passkeys.

## Back up your vault

| Platform | Encrypted file |
| --- | --- |
| Windows | `%LOCALAPPDATA%\Velin\velin.bin` |
| macOS | `~/Library/Application Support/Velin/velin.bin` |
| Android | `velin.bin` in the app's private `no_backup` directory |

On desktop, quit Velin from the tray or menu bar and copy the encrypted file to a separate, protected drive. Keep earlier backups because deletions sync across devices. Store your master password separately from the backup.

Velin derives the vault key with Argon2id and encrypts the file with XChaCha20-Poly1305. The default idle timeout is five minutes. Malware on a compromised device can still capture keystrokes or read an unlocked vault. Read the [security guide](docs/security.en.md) for limitations and recovery steps.

---

<p align="center"><a href="docs/build.en.md">Build from source</a>　·　<a href="docs/bridge.en.md">Core API</a>　·　<a href="https://github.com/Lxg1c/Velin/issues">Report an issue</a></p>
<p align="center"><sub>The glass panels and page design draw inspiration from <a href="https://github.com/fursonek/smooth">Smooth</a>. All demos use fictional data and inactive QR codes.</sub></p>
