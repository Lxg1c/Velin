# Velin for Android

[Velin overview](../README.md) · [Security](../docs/security.en.md) · [Build guide](../docs/build.en.md) · [Russian guide](README.md)

This guide covers Velin 0.1.11. The app interface is in Russian. Button and menu names below are English translations.

## Install or update

You need Android 8.0 or later on an ARM64 or x86-64 device with an up-to-date Android System WebView.

1. Download `Velin-Android.apk` and `SHA256SUMS.txt` from the same [GitHub release](https://github.com/Lxg1c/Velin/releases).
2. Compare the APK’s SHA-256 hash with its entry in the checksum file. Stop if they differ.
3. Open the APK. If Android asks for permission to install apps from this source, you can turn that permission off again after installation.

**To update, install the new APK over the existing app.** Android requires the same signing key. If the update fails, check the source and version of the APK before doing anything else. Uninstalling Velin erases the local vault. Android backups exclude its private storage. Before uninstalling, verify that you can open your records on another device.

From 0.1.11, open **Settings → Updates** to check manually or turn automatic downloads off. Tap **Install** when a verified update is ready. If Android asks for permission, allow installation from Velin only if you trust the source. Return to Velin, unlock again and tap **Install**. Confirm in the system installer. You can revoke this permission in Android settings afterward.

## Create your first vault

Choose a unique master passphrase, enter it twice and tap **Create vault**. Both fields start empty. The password recommendations are optional. Keep a safe copy of your master password outside Velin. You need it to connect a new device, and Velin cannot change or recover it.

> **Opening a link clears unsaved input.** The OWASP and ITU links under **Password tips** open in your external browser. Read them before typing your master password. Switching apps or turning off the screen locks Velin and discards unsaved edits.

## Connect to an existing vault

If you already use Velin on another device, connect to that vault during setup. Creating a vault with the same master password produces a separate vault.

1. Connect both devices to the same trusted Wi-Fi network. On the device with your vault, open Velin and choose **Settings → Share over Wi-Fi → Show code**.
2. On the phone’s first screen, tap **Wi-Fi → Scan QR code**. You can also enter the host’s IP address and the 26-character code by hand.
3. Enter the existing master password in Velin on the phone and tap **Connect**. Keep both vaults unlocked and Velin in the foreground on both devices until they finish syncing.

Request a fresh code for each attempt. Velin asks for camera access only when you scan a code. [ZXing Core](https://github.com/zxing/zxing) processes frames on the phone. Velin saves no pictures to the gallery.

If your vault already syncs through WebDAV, select **VPS / WebDAV** on the first screen and use the same HTTPS file address and master password.

## Use your vault

- **Copy a field.** Open a service, tap **Copy** beside the field you need, then paste it into the other app. Android has no global Velin keyboard shortcut. Velin marks the clipboard item as sensitive and tries to clear it after 30 seconds if you haven’t copied something else. If Android blocks background clipboard access, Velin tries again when you return. Clearing the clipboard is never guaranteed.
- **Import passwords.** Tap **Settings → Import passwords from CSV → Choose file**. Select one UTF-8 `.csv` file up to 4 MiB. Review the rows, select the ones you want and tap **Import**. Check the imported entries, then delete the plaintext CSV and any copies.
- **Add a service icon.** In the service editor, tap **Add icon** or **Replace icon**. Choose a local PNG, JPEG or WebP file up to 4 MiB. Velin stores a smaller copy inside the encrypted entry.

The Android file picker grants access only to the selected file. If you leave the picker open for 45 seconds, Velin locks and discards unsaved changes.

## Fill a field from the keyboard

1. Open Velin and choose **Settings → Android Autofill → Choose in Android**. Select Velin as the system autofill provider. This may replace the provider you currently use.
2. Focus a login or password field in a supported app. Tap the Velin action. On Android 11+ a [compatible keyboard](https://developer.android.com/identity/autofill/ime-autofill) can display it above the keys. Android 8+ can also show a menu by the field.
3. Check the recipient package and the actual address in the browser. The app supplies any displayed domain. Velin does not verify ownership of that domain.
4. Authenticate with Android if enabled or enter your master password. Choose an account, select one field and confirm. Repeat for another field.

The suggestion has no account details. Velin sends the selected value through Android without copying it to the clipboard. The picker has a separate 90-second limit. Android 12+ receives a request for an [ephemeral dataset](https://developer.android.com/reference/android/view/autofill/AutofillManager#EXTRA_AUTHENTICATION_RESULT_EPHEMERAL_DATASET). Older systems may keep the value for the rest of the autofill session. Some forms suppress suggestions. In that case, open the entry in Velin and copy the field manually.

## Unlock with Android

On Android 11 or later with a screen lock, Velin offers quick unlock after you create, connect or open a vault with your master password. Tap **Enable** and confirm in the Android dialog. The next time you open the vault, Android asks automatically. If you cancel, tap **Fingerprint or screen lock** to retry or use your master password.

**Later** postpones the offer until the next master password sign-in. Check **Don’t ask again** and tap **Close** to hide it on this phone. Disabling quick unlock also hides the offer. This preference stays on the phone across app updates. You can enable the feature anytime in **Settings → Fingerprint or screen lock → Enable quick unlock**.

Each unlock requires a Class 3 biometric or the device’s screen lock PIN, pattern or password. Anyone who can pass that check can open this vault on the phone.

Velin encrypts a local copy of the vault key material with an AES-GCM key in Android Keystore that requires [authentication for each use](https://developer.android.com/identity/sign-in/biometric-auth#auth-per-use). **Disable quick unlock** deletes both the encrypted copy and the Keystore key. Keep your master password available in case you reset your screen lock, lose access to the key or reinstall Velin.

## Approve a desktop unlock

First connect the phone to the computer’s vault over Wi-Fi and enable quick unlock on the phone. Keep both devices on the same trusted network.

1. On the computer, open **Settings**. Under **Connected devices**, match the device ID shown on your phone. Select **Unlock with phone → Allow** for that phone.
2. On the computer’s Velin lock screen, select **Unlock with phone**.
3. Unlock Velin on the phone, tap **Settings → Approve desktop unlock** and scan the one-time QR code on the computer.
4. Check the computer’s IP address before confirming in the Android system dialog.

Only scan a sign-in code you just requested on your own computer. The QR code for adding a device cannot authorize a sign-in.

## Build from source

On Linux or macOS, install Rust stable, JDK 17, Gradle 8.9 and Android SDK Command-line Tools. Set `ANDROID_HOME` to your SDK directory. Run these commands from the repository root.

```bash
rustup target add aarch64-linux-android x86_64-linux-android
sdkmanager 'platforms;android-35' 'build-tools;35.0.0' 'ndk;27.3.13750724'
bash android/build.sh
```

The script builds Rust libraries for both architectures, runs Android unit tests and verifies the APK signature and alignment. The default output is `android/build/outputs/apk/debug/android-debug.apk`. This debug build uses the separate application ID `dev.velin.app.debug`. Use fictional data for testing.

For a signed release, supply the signing variables through a secrets manager and run `bash android/build.sh` again.

| Environment variable | Value |
| --- | --- |
| `VELIN_KEYSTORE` | Absolute path to your signing keystore |
| `VELIN_STORE_PASSWORD` | Keystore password |
| `VELIN_KEY_ALIAS` | Signing key alias |
| `VELIN_KEY_PASSWORD` | Signing key password |
| `VELIN_VERSION_CODE` | Optional integer override. Version 0.1.11 defaults to 12. Increase it for each update. |

The signed APK is at `android/build/outputs/apk/release/android-release.apk`. Back up your signing key for future updates and keep the keystore and passwords outside the repository. An APK signed with your own key cannot update an official Velin installation.
