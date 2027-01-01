# Velin 0.1.11 native bridge

The bundled page sends a JSON string through `window.ipc.postMessage` on desktop or `window.Velin.postMessage` on Android. Each request carries a numeric `id`, a command name in `cmd` and any arguments at the top level. Native code calls `window.receive` with an object containing the same `id`, an `ok` flag and either `data` or `error`. Mode changes and automatic locking arrive separately as events with `event` set to `quick`, `normal` or `locked`.

Never log request or response bodies. Editor input, CSV imports and individual field values can contain plaintext secrets. Only the bundled page may use the bridge. Keep external pages out of the WebView.

## Session

A worker owns one `velin_core::Engine` for the app's private data directory. Closing or minimizing the window, dismissing the picker and choosing Lock end the session. A successful desktop fill hides the picker and sends the `filled` event. The page clears its contents, the shell discards the destination and pending replies, and the native session remains unlocked. The next shortcut captures a new destination. The native shell calls `expire()` every two seconds to check the configured idle timeout and process pending LAN requests. Sync does not reset the idle timer.

Desktop stores the main window's logical width, height and maximized state in `window.json` next to `hotkey.txt`. Compact windows keep separate dimensions. Missing or invalid settings fall back to 920 × 720, bounded by the current display's work area.

| Command | Arguments and result |
| --- | --- |
| `platform` | Returns `os`, `quick`, `hotkey` and `hotkeyError`. |
| `hotkey` | Desktop only. Pass the new shortcut in `hotkey`. Returns updated platform information. |
| `state` | Returns `exists`, `unlocked`, `entries`, `sync` and `phone`. An unlocked vault also includes `phoneId` and `idleMinutes`. Entry summaries include the ID, revision, service name, account label, icon, conflict status, field labels and secrecy flags. Field values are omitted. |
| `resize` | Desktop only. Set `mode` to `auth`, `main` or `quick`. In `auth` mode, `height` is the content height in CSS pixels, limited to the available work area. |
| `passwordGuide` | Opens one of two fixed sources in the external browser during setup. See the request format below. |
| `create`, `unlock` | Pass the master password in `master`. Returns the vault state. |
| `lock`, `touch`, `hide` | Lock the vault, reset the idle timer after user activity or hide the desktop window, respectively. |
| `setIdle` | While unlocked, set `minutes` to 1, 5, 15, 30, 60, 240 or 480. The authenticated local setting defaults to 5 and stays out of sync. |

## First-run password guidance

In 0.1.11 the user chooses and confirms a master password. The interface checks the confirmation locally and sends only `master` with `create`. The suggestion to use at least 15 characters and avoid repetitions and common sequences is advisory. The core accepts a nonblank master password of up to 4,096 UTF-8 bytes. The entry editor still has its own `generate` command.

For `passwordGuide`, send exactly three keys in the order shown. Use the interface's `request` helper to get the compact JSON format expected on Android. The only valid `guide` values are the lowercase strings `owasp` and `itu`.

```json
{"id":1,"cmd":"passwordGuide","guide":"owasp"}
```

```json
{"id":2,"cmd":"passwordGuide","guide":"itu"}
```

Native code maps `owasp` to OWASP ASVS 5.0.0 § 6.2 and `itu` to the ITU-T X.1283 PDF, page 11. Both URLs are fixed in the native code. The bridge rejects other selections and extra arguments, including URLs supplied by the page. No password data goes to the browser. A successful browser handoff returns `true`. Failure to open the browser returns an error.

```json
{"id":1,"ok":true,"data":true}
```

## Device unlock, autofill and desktop approval

Desktop approval uses a one-time QR code valid for 90 seconds. It requires a paired Android phone and the desktop host on the same private network. The five-minute pairing code serves a different purpose. See the [Android instructions](../android/README.en.md) for setup.

| Command | Arguments and result |
| --- | --- |
| `deviceStatus` | Returns `available` and `enabled`. Android adds `offerDismissed` (defaults to false). Desktop adds `persistent`, `tokenAvailable` and `tokenEnabled`. |
| `dismissDeviceOffer` | Android only, while unlocked. Takes no arguments and returns null after saving the local preference to hide the quick unlock offer. Manual setup remains available. |
| `enableDevice`, `disableDevice` | Manage local system unlock while unlocked. Enabling on desktop also requires `master`. |
| `unlockDevice` | Request system verification and return the unlocked state. |
| `enableToken`, `disableToken`, `unlockToken` | Desktop YubiKey. Enabling requires `master` and a configured `slot` (1 or 2). The native worker runs ykman. |
| `autofillStatus`, `enableAutofill` | Android only. Query `available` and `enabled`, or open the Android provider chooser. The native picker has separate JNI calls and cannot read field values through the page. |
| `approveDesktop` | Android scans the request, checks the address and asks for user approval and system authentication. Returns `null`. The scanned payload and keys stay in native code on the phone. |
| `enablePhone`, `disablePhone` | On the desktop host, pass a paired phone's ID in `device` to authorize it. Disabling removes that authorization. Both return the vault state. |
| `beginPhone` | From the desktop lock screen, optionally pass `address`. Returns `qr`, `address`, `addresses` and `remaining` in seconds. |
| `pollPhone`, `cancelPhone` | Polling returns `null` while waiting, the vault state after unlock or an error on expiry. Cancelling closes the listener. |

## Entries and CSV import

| Command | Arguments and result |
| --- | --- |
| `save` | Set `entry` to an existing ID or `null` for a new entry. Pass `revision`, `name`, `account`, an optional `avatar` and a nonempty `fields` array. Each field has `label`, `value` and `secret`. |
| `edit`, `delete` | Pass `entry` and `revision`. Editing returns the full entry. Deleting returns the updated state. |
| `reveal`, `copy`, `insert` | Pass `entry`, `revision` and a zero-based `index`. Only `reveal` returns the value. The native shell handles copying and desktop quick fill. |
| `generate` | Returns a random 24-character password for an entry in an unlocked vault. |
| `previewCsv` | Pass the selected UTF-8 file's contents in `csv`. Returns `rows` with preview metadata and a `skipped` count. Each row includes `index`, `name`, `login`, the host in `url` and a `duplicate` flag. |
| `importCsv`, `cancelCsv` | Pass the selected row numbers in `indices` to import. Cancelling or locking discards the pending preview. |

An `avatar` contains 48 × 48 RGBA pixels encoded as exactly 12,288 standard Base64 characters with no prefix. Omit `avatar` in `save` to keep the current icon. Use `null` or an empty string to remove it. Entry summaries and `edit` return an empty string when there is no icon. The core never receives the original image file or its path.

## Connections

| Command | Arguments and result |
| --- | --- |
| `hostLan` | Start accepting connections on the host device. |
| `pairCode`, `cancelPair` | Create an invitation for the selected `address` with a pairing code, QR matrix and expiry time, or revoke the invitation. |
| `scanQr` | During initial pairing on Android, scan a code and return a string in the format `velin:1:IPv4:BASE32`. |
| `joinLan`, `connectLan` | Pass `address` and `code`. On first use, `joinLan` also requires `master`. Use `connectLan` for an existing local copy of the same vault. |
| `revoke` | Pass the client's full ID in `device` to remove it from the host. |
| `join`, `connect` | Pass the WebDAV settings in `url`, `login` and `password`. To open an existing remote vault on first use, `join` also requires `master`. |
| `sync`, `disconnect` | Exchange changes or stop syncing while keeping local entries. |

See the [security model](security.en.md) for protocol details and limitations.

## Application updates

Only `updateStatus` is available while locked. It returns `version`, `automatic`, `ready` (verified version or null), `checked` (Unix seconds) and `failed`. If due, it checks GitHub and stages the verified package on a separate worker. `checkUpdate` forces the same check. `setAutoUpdate` takes a boolean `enabled` and persists the preference locally. `installUpdate` takes only `version`, verifies the staged package again and hands it to the OS after a user action. The WebView cannot specify paths, URLs or installer arguments.

When the system method is enabled and available, the UI requests `unlockDevice` once per opening. On Android, `deviceStatus.autoUnlock` can suppress this prompt after interruption. Canceling, locking or re-rendering leaves retry under user control.
