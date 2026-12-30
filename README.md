English · [Русский](README.ru.md)

<p align="center"><img src="docs/banner-en.png" width="100%" alt="Velin. Your passwords on your devices."></p>

<p align="center"><b>A Rust password manager for Windows, Android and macOS</b><br>Keep an encrypted vault on each device. Sync over your home network. Pick the exact field to fill.</p>

<p align="center">
  <a href="https://github.com/Lxg1c/Velin/releases/download/v0.1.2-beta.3/Velin-Setup-x64.exe"><img src="docs/windows.svg" width="31%" alt="Download the Windows x64 installer"></a>
  <a href="https://github.com/Lxg1c/Velin/releases/download/v0.1.2-beta.3/Velin-Android.apk"><img src="docs/android.svg" width="31%" alt="Download the Android APK"></a>
  <a href="https://github.com/Lxg1c/Velin/releases/download/v0.1.2-beta.3/Velin-macOS-universal.dmg"><img src="docs/macos.svg" width="31%" alt="Download the macOS disk image for Apple silicon and Intel"></a>
</p>

<p align="center"><a href="https://github.com/Lxg1c/Velin/releases/tag/v0.1.2-beta.3">Version 0.1.2 beta 3</a>　·　<a href="https://github.com/Lxg1c/Velin/releases/download/v0.1.2-beta.3/SHA256SUMS.txt">SHA-256 checksums</a>　·　<a href="docs/security.md">Security (RU)</a>　·　<a href="docs/build.md">Build guide (RU)</a></p>

> [!IMPORTANT]
> This beta has not had an independent security audit. Try it with fictional entries first. Keep another secure copy of important passwords and recovery codes.

## First launch

The app is in Russian. This guide includes the labels you'll see on screen.

**On your first device**, Velin fills both password fields with the same random 24-character password. **Сгенерировать** (Generate) replaces both values. Each eye button reveals only its own field. Record the password somewhere safe outside Velin, then check **Я сохранил мастер-пароль** (“I've saved my master password”). Choose **Создать хранилище** to create your vault.

You can edit either field independently. To change one character, correct it in both places. **Совпадают** means the passwords match. To use your own passphrase, replace both values. Velin rejects blank passwords. We recommend a unique passphrase of at least 16 characters. **There is no password reset.** You'll need the master password to open a backup or connect a new device.

![Revealing and recording a generated master password during setup](docs/master.gif)

**On your next device**, under **Уже есть хранилище?** (Already have a vault?), choose **По Wi-Fi** to [pair it with your existing vault](#pair-a-phone-or-another-computer) or **WebDAV** to open a remote vault. Creating another vault with the same password gives you two independent vaults.

<details>
<summary><b>Installation instructions</b></summary>

| Platform | How to install |
| --- | --- |
| [Windows x64](https://github.com/Lxg1c/Velin/releases/download/v0.1.2-beta.3/Velin-Setup-x64.exe) | Run the installer and open Velin from the Start menu. It uses [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/). The installer has no publisher signature. |
| [Android 8+](https://github.com/Lxg1c/Velin/releases/download/v0.1.2-beta.3/Velin-Android.apk) | Open the APK on an ARM64 or x86-64 device with an up-to-date Android System WebView. See the [Android guide (RU)](android/README.md). |
| [macOS 12+](https://github.com/Lxg1c/Velin/releases/download/v0.1.2-beta.3/Velin-macOS-universal.dmg) | Open the disk image and drag Velin into Applications. The universal build supports Apple silicon and Intel. It hasn't been tested on a Mac. macOS may block it because it lacks Apple Developer ID signing and notarization. You can also [build from source (RU)](docs/build.md). |

All three downloads are on [GitHub Releases](https://github.com/Lxg1c/Velin/releases). Sign in if the repository is private. Compare the SHA-256 hash of your download with the checksum listed for the same release.

</details>

## Several accounts for one service

Click **+** next to **Сервисы** (Services). Enter the service name and an optional account label. For example, you can have two Steam entries labelled “Personal” and “Work”. Search matches both the service name and the account label.

Each entry starts with email and password fields. Rename or remove them, add a username, PIN or recovery codes, and choose which values to hide. The dice button generates a random 24-character password.

Service names appear as text by default. To add your own icon, open the entry editor and select a local PNG, JPEG or WebP file up to 4 MiB. Velin keeps a 48 × 48 thumbnail inside that encrypted entry. You can replace or remove it at any time. The app never asks a website for its logo.

Each entry needs at least one populated field. You can add as many fields and accounts as fit in the 8 MiB vault.

![Two Steam accounts with different labels and custom fields](docs/vault.png)

## Fill a single field

1. Check the website address or app name, then click the field you want to fill.
2. Press <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>Space</kbd> on Windows or <kbd>⌘</kbd> + <kbd>Shift</kbd> + <kbd>Space</kbd> on Mac. Unlock Velin if prompted.
3. Search for the service or account label. Use the arrow keys and <kbd>Enter</kbd> to choose an entry, then a field. Press <kbd>Esc</kbd> to cancel.

![Finding a Steam account and choosing its password in the compact picker](docs/quick-en.gif)

Change the shortcut in **Настройки → Быстрая вставка** (Settings → Quick fill). macOS requires Accessibility permission. Velin types the selected value directly and leaves the form for you to submit. It may cancel if focus changes. It cannot verify the website's domain or the exact field inside a browser tab.

On Android, open the entry and copy the value you need. This beta doesn't integrate with Android Autofill. Other apps may read the clipboard. Velin tries to clear its copy after 30 seconds if the clipboard is unchanged.

## Pair a phone or another computer

Pick a host, such as your home computer. Your devices can sync through it without a cloud account.

1. Connect both devices to the same trusted private network. The computer can use Ethernet on the same router.
2. On the host, open **Настройки → Раздавать по Wi-Fi → Показать код** (Settings → Share over Wi-Fi → Show code). If several addresses appear, select the one on your home network.
3. On the new phone, choose **По Wi-Fi → Сканировать QR-код**. You can also enter the address and one-time code manually on any device.
4. Enter your master password in Velin on the new device. Check that its device ID matches the ID shown in the host's settings.

![Pairing a phone with an example QR code](docs/pair.gif)

**The pairing code lasts five minutes.** Request a fresh code for each attempt. The QR code contains no master password, but anyone who sees it could request an encrypted copy of your vault. Keep it private. The demo uses an inactive code.

Edits save locally right away. Keep Velin unlocked on both devices and open on your phone. Clients sync when you unlock the vault, after edits and roughly once a minute. Two clients need access to the host to exchange changes. If you edit the same entry offline on two devices, review both versions before deleting either one.

### Unlock with Android

On a supported Android 11+ device with a secure screen lock, open Velin with your master password. Go to **Настройки → Отпечаток или код экрана → Включить быстрый вход** and confirm the system prompt. This is optional. [Android Keystore requires authentication for each use](https://developer.android.com/identity/sign-in/biometric-auth#auth-per-use) of Velin's device key, using a strong biometric or the phone's screen lock PIN, pattern or password.

Anyone who can pass that check can open Velin on the phone. Keep your master password separately. A screen lock reset, loss of the device key or reinstalling the app can leave quick unlock unavailable. Uninstalling the app also deletes its local vault.

### Approve a desktop unlock from your phone

Update all devices to 0.1.1 or later before enabling phone approval or saving custom icons. Older builds cannot read the new fields. After pairing, enable Android quick unlock as described above. Keep both devices on the same private network.

1. On the desktop host, open **Настройки**. Match the phone's ID under **Подключённые устройства**, then choose **Вход с телефона → Разрешить**. Only one phone can hold this permission at a time.
2. On Velin's desktop lock screen, choose **Войти с телефона**. This creates a separate **90-second unlock QR code**.
3. Open and unlock Velin on the phone. Choose **Настройки → Подтвердить вход на компьютере**, scan the code, check the computer's address and authenticate with Android.

Only approve a code you just requested on your own computer. To turn this off while keeping Wi-Fi sync, choose **Отключить вход** next to that phone on the host.

![Desktop unlock request and Android approval button with an inactive example QR code](docs/approval.png)

<details>
<summary><b>Connection problems or a lost device</b></summary>

- Check the host address. Guest Wi-Fi often isolates devices. Velin uses a private IPv4 address and TCP port 47631. Keep this port closed to the internet.
- If the host's IP address changes, lock and reopen the host vault. Verify the client still has its local copy, disconnect it in Settings and pair it again.
- If a phone goes missing, choose **Отозвать** (Revoke) next to its ID on the host. This stops future sync. Previously saved data stays on the phone. Change any service passwords that may have been exposed.

</details>

<details>
<summary><b>When your devices rarely share a network</b></summary>

You can opt into WebDAV over HTTPS. On the first device, supply a direct URL for a new file in an existing folder, your login and an app password. On the next device, choose **WebDAV** and enter the same settings and master password. The server must support strong ETags and conditional writes. Disconnect the current sync mode before switching. Phone approval requires local pairing.

</details>

## Import passwords from a browser

Export your saved logins to CSV using your browser's built-in tools. See the instructions for [Google Password Manager in Chrome](https://support.google.com/chrome/answer/13068232?hl=en) or [Firefox](https://support.mozilla.org/en-US/kb/export-login-data-firefox).

In Velin, open **Настройки → Импорт паролей из CSV**. Choose the file, then select individual rows or **Выбрать все** (Select all). Filter by service, login or website. Velin skips exact duplicates and keeps entries with different passwords separate.

![Previewing a CSV file and selecting two accounts to import](docs/import-en.gif)

> [!WARNING]
> The CSV contains plaintext passwords. Keep it out of chats, cloud storage and source control. After checking your imported entries, delete the file and any copies.

Velin accepts compatible UTF-8 exports from Chrome, Edge, Firefox, Safari and other managers. Use commas, semicolons or tabs as separators. Each file can contain up to 5,000 rows and be up to 4 MiB. CSV import does not transfer passkeys.

## Find and back up your vault

| Platform | Encrypted file |
| --- | --- |
| Windows | `%LOCALAPPDATA%\Velin\velin.bin` |
| macOS | `~/Library/Application Support/Velin/velin.bin` |
| Android | `velin.bin` in the app's private `no_backup` directory |

On desktop, quit Velin from the tray or menu bar and copy the encrypted file to a separate, protected drive. Keep earlier backups because deletions sync across devices. Store your master password separately from the backup.

Velin derives the vault key with Argon2id and encrypts the file with XChaCha20-Poly1305. The vault locks after five minutes of inactivity. Malware on a compromised device can still capture keystrokes or read an unlocked vault. See [security and limitations (RU)](docs/security.md).

---

<p align="center"><a href="docs/build.md">Build from source (RU)</a>　·　<a href="docs/bridge.md">Core API (RU)</a>　·　<a href="https://github.com/Lxg1c/Velin/issues">Report an issue</a></p>
<p align="center"><sub>The glass panels and page design draw inspiration from <a href="https://github.com/fursonek/smooth">Smooth</a>. All demos use fictional data.</sub></p>
