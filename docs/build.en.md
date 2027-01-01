# Building Velin 0.1.11

Run the commands below from the repository root. This is a Cargo workspace. Use stable Rust and the committed `Cargo.lock`. The tests use fictional data. The LAN tests need loopback access and a free TCP port 47631.

| Directory | Contents |
| --- | --- |
| [core](../core/src/) | Vault encryption, local storage, sync and CSV import |
| [desktop](../desktop/src/) | Windows and macOS WebView, tray menu, keyboard shortcuts and quick fill |
| [android-bridge](../android-bridge/src/) | Rust bindings for the Java Native Interface (JNI) |
| [android](../android/) | Android WebView, app lifecycle, camera and system file picker |
| [ui](../ui/) | Local interface shared by all three platforms |
| [tests/ui](../tests/ui/) | Interface tests and demo generator |

## Windows x64

Install the MSVC Rust toolchain, Visual Studio Build Tools with C++ support, the Windows SDK and the WebView2 Runtime. To build the installer, add NSIS to your `PATH`.

```powershell
cargo test --locked --release --workspace
cargo build --locked --release -p velin-desktop
makensis -INPUTCHARSET UTF8 windows/installer.nsi
```

The executable is `target/release/velin.exe`. The installer is `target/release/Velin-Setup-x64.exe`. It installs Velin for the current user. Uninstalling leaves the vault on disk.

For a GNU build, copy the x64 `WebView2Loader.dll` from the matching `webview2-com-sys` package into `target/release/` beside `velin.exe`. Use the following packaging command to include the DLL, as in the Windows release installer.

```powershell
makensis -INPUTCHARSET UTF8 -DGNU_LOADER windows/installer.nsi
```

Run the WebView2 startup test separately in an interactive Windows session.

```powershell
cargo test --locked --release -p velin-desktop bundled_webview -- --ignored
```

## macOS 12 or later

Install Rust and the Xcode Command Line Tools on a Mac. The packaging script combines the Apple Silicon and Intel builds, applies an ad hoc signature to the app and verifies the disk image.

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo test --release --locked
bash macos/package.sh
```

The script writes `dist/Velin-macOS.dmg`. Distribution with Developer ID requires a signing certificate and Apple notarization.

The 0.1.11 release image was cross-compiled on Windows. Both Mach-O slices have ad hoc signatures. The build checks covered both architectures and the HFS+ file system. Launching the app on a Mac remains unverified.

To package a prepared `Velin.app` outside macOS, use the [Rust packaging tool](../macos/dmg/src/main.rs). It copies just the three files in this build's bundle layout, `Info.plist`, `Velin.icns` and the `Velin` executable. It checks file permissions and HFS+ integrity and refuses to overwrite an existing image. For a signed bundle with additional resources, use the macOS script above.

```bash
cargo run --release --locked --manifest-path macos/dmg/Cargo.toml -- path/to/Velin.app Velin-macOS-universal.dmg
```

## Android

Follow the [Android build instructions](../android/README.en.md). Debug and release builds have separate application IDs. Sign updates with the same key as the installed release. Keep a backup of that key outside the repository.

## Interface tests and demos

The build embeds the interface in the app. You only need Node.js for the UI tests and demo assets. The tests use a mock [native bridge](bridge.en.md) and fictional accounts.

```bash
npm install --prefix tests/ui
npm exec --prefix tests/ui -- playwright install chromium
node tests/ui/test.cjs
```

Run the demo generator from the repository root. It writes the resulting images and GIFs to `docs/`.

| Output | Command |
| --- | --- |
| English demos | `node tests/ui/demos.cjs --en` |
| Russian demos | `node tests/ui/demos.cjs` |
| English vault setup walkthrough only | `node tests/ui/demos.cjs --en --master-only` |
| Russian vault setup walkthrough only | `node tests/ui/demos.cjs --master-only` |

## GitHub Actions and releases

The [build workflow](../.github/workflows/build.yml) runs on tags matching `v*`. To run it manually, choose **Actions → Build Velin → Run workflow**. The workflow produces a Windows executable, a macOS disk image and a debug APK. Build the signed Android release separately.

Keep user vaults, CSV exports, signing keys and device settings out of GitHub. See the [security model](security.en.md) for details.

Use the version number alone for the GitHub release title, for example `0.1.11`. Use `v0.1.11` for the tag. Show the same number without “Beta” in both READMEs and update their download links to point to the tag. Set the prerelease flag separately on GitHub.

## Sign the release

On the Windows release machine, put the verified `Velin-Setup-x64.exe`, `Velin-Android.apk` and `Velin-macOS-universal.dmg` for the version in `core/Cargo.toml` in one folder. Run PowerShell 7 from the repository root.

```powershell
./tools/sign-update.ps1 -Folder ./dist
$env:VELIN_TEST_RELEASE = (Resolve-Path ./dist).Path
cargo test --locked --release -p velin-core update::tests::packaged_update -- --ignored
```

Upload all three installers, `SHA256SUMS.txt` and `Velin-Update.sig` to a draft with the exact version tag. Verify all five digests before publishing. To check the public download without running the installer, run `cargo test --locked --release -p velin-core update::tests::github_download -- --ignored`.

The RSA-3072 signing key `Velin.Release.v1` is non-exportable and bound to the Windows user that created it. Only the public modulus is in the repository. The one-time `-Initialize` option refuses to overwrite an existing pin. Loss of the key requires distributing a trusted replacement app manually. Protect the release account and machine. A checksum file alone cannot authorize an update.
