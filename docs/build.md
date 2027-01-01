# Сборка Velin

В корне находится рабочая область Cargo. Используйте актуальный стабильный Rust и зафиксированный `Cargo.lock`. Проверки выполняются на синтетических данных. Для теста LAN нужны свободный локальный порт TCP 47631 и доступ к loopback.

| Каталог | Назначение |
| --- | --- |
| [core](../core/src/) | Шифрование, локальная запись, обмен по сети и импорт CSV |
| [desktop](../desktop/src/) | Windows и macOS, WebView, меню в трее, сочетания и ввод |
| [android-bridge](../android-bridge/src/) | JNI-адаптер Rust |
| [android](../android/) | WebView, жизненный цикл Android, камера и системный выбор файла |
| [ui](../ui/) | Общая локальная страница без сетевых зависимостей |
| [tests/ui](../tests/ui/) | Сценарии интерфейса и генератор демонстраций |

## Windows x64

Нужны Rust MSVC, Visual Studio Build Tools с C++ и Windows SDK, WebView2 Runtime. Для установщика добавьте NSIS в PATH. Команды выполняются из корня репозитория.

```powershell
cargo test --locked --release --workspace
cargo build --locked --release -p velin-desktop
makensis -INPUTCHARSET UTF8 windows/installer.nsi
```

Программа появится в `target/release/velin.exe`, установщик в `target/release/Velin-Setup-x64.exe`. Для GNU-сборки положите рядом с программой x64-версию WebView2Loader.dll из соответствующего пакета webview2-com-sys и передайте `-DGNU_LOADER` в makensis. Установщик ставит программу для текущего пользователя и при удалении оставляет хранилище на диске.

Проверка загрузки WebView2 в интерактивной сессии Windows запускается отдельно.

```powershell
cargo test --locked --release -p velin-desktop bundled_webview -- --ignored
```

## macOS 12 или новее

Нужны Xcode Command Line Tools и Rust. Скрипт создаёт универсальное приложение и образ с локальной подписью. Для распространения с Developer ID понадобятся сертификат и нотариальное заверение Apple.

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo test --release --locked
bash macos/package.sh
```

Результат — `dist/Velin-macOS.dmg`. Первый тестовый образ в Releases собран кросс-компиляцией на Windows с локальными подписями срезов Mach-O. В нём проверены архитектуры и структура HFS+. Проверка запуска на настоящем Mac остаётся отдельной задачей.

Для упаковки уже подготовленной папки `Velin.app` вне macOS в репозитории есть отдельная [утилита на Rust](../macos/dmg/src/main.rs). Она предназначена для структуры именно этой тестовой сборки и переносит три файла — Info.plist, Velin.icns и исполняемый Velin. Для подписанного комплекта с дополнительными ресурсами используйте штатный скрипт macOS. Утилита проверяет права доступа и целостность полученного HFS+ и отказывается перезаписывать существующий образ.

```bash
cargo run --release --locked --manifest-path macos/dmg/Cargo.toml -- path/to/Velin.app Velin-macOS-universal.dmg
```

## Android

См. [инструкции Android](../android/README.md). Для обновлений требуется тот же ключ подписи. Храните его отдельно от репозитория. Тестовая сборка и выпуск имеют разные идентификаторы приложения.

## Интерфейс и документация

Интерфейс встраивается в программу при сборке. Node нужен только для тестов интерфейса и создания GIF. В тестах используется заглушка нативного канала с вымышленными записями.

```bash
npm install --prefix tests/ui
npm exec --prefix tests/ui -- playwright install chromium
node tests/ui/test.cjs
node tests/ui/demos.cjs
node tests/ui/demos.cjs --en
```

Для обновления только демонстрации создания хранилища добавьте `--master-only`. Параметр `--en` переводит подписи и интерфейс на демонстрационном стенде. Установленная программа остаётся на русском языке.

[GitHub Actions](../.github/workflows/build.yml) можно запустить вручную через **Actions → Build Velin → Run workflow**. Там собирается тестовый APK. Подписанный APK для обновлений создаётся отдельно. На GitHub не должны попадать пользовательские хранилища, CSV, ключи подписи и настройки устройств.

## Название релиза

В заголовке нового релиза на GitHub указывайте только номер версии, например `0.1.11`. Для тега используйте `v0.1.11`. В обеих версиях README показывайте тот же номер без слова Beta и обновляйте ссылки на скачивание по тегу. Статус предварительного выпуска задаётся отдельно в настройках релиза.

## Подпись обновлений

На компьютере выпуска Windows положите проверенные файлы `Velin-Setup-x64.exe`, `Velin-Android.apk` и `Velin-macOS-universal.dmg` для версии из `core/Cargo.toml` в одну папку. Выполните в PowerShell 7 из корня репозитория.

```powershell
./tools/sign-update.ps1 -Folder ./dist
$env:VELIN_TEST_RELEASE = (Resolve-Path ./dist).Path
cargo test --locked --release -p velin-core update::tests::packaged_update -- --ignored
```

В черновик с точным тегом версии добавьте три установщика, `SHA256SUMS.txt` и `Velin-Update.sig`. Сверьте все пять файлов до публикации. После неё запустите `cargo test --locked --release -p velin-core update::tests::github_download -- --ignored` для проверки загрузки без установки.

Неэкспортируемый ключ RSA-3072 `Velin.Release.v1` привязан к пользователю Windows, который его создал. В репозитории находится только открытый модуль ключа. Параметр первичной настройки `-Initialize` не перезаписывает существующий открытый ключ. При потере закрытого ключа потребуется вручную распространить доверенную сборку с новым открытым ключом. Ограничьте доступ к учётной записи и компьютеру выпуска.
