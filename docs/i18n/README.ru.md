<div align="center">
  <a href="https://atlasnative.com"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/hero-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/hero-light.webp"><img src="../images/readme/hero-dark.webp" alt="Окно файлового менеджера Atlas" width="100%"></picture></a>
  <br>
  <h3>Файловый менеджер со скоростью мысли.</h3>
  <p>Нативный, с GPU-ускорением и local-first — написан на Rust и GPUI для Windows и Linux.</p>
  <p><sub><a href="../../README.md">English</a> · <a href="README.es.md">Español</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.de.md">Deutsch</a> · <a href="README.fr.md">Français</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <b>Русский</b></sub></p>
  <p>
    <a href="https://apps.microsoft.com/detail/9MX95D1GDMR3">Microsoft Store</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="#установка">Linux</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="https://atlasnative.com">Сайт</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="https://atlasnative.com/benchmarks">Бенчмарки</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="https://discord.gg/aeAvQ27bgG">Discord</a>
  </p>
</div>

<br>

## Тизер

<div align="center">
  <a href="https://atlasnative.com/media/atlas-teaser.mp4"><img src="../images/readme/teaser.webp" alt="Тизер-видео Atlas" width="100%"></a>
  <p><sub>Полный тизер 2:28 со звуком: <a href="https://atlasnative.com/media/atlas-teaser.mp4">1080p60 MP4</a> · <a href="https://atlasnative.com">atlasnative.com</a></sub></p>
</div>

<br>

## Производительность

<p>Построен на нативных примитивах ОС — перечисление ядра через <code>NtQueryDirectoryFile</code>, O(1) виртуализированный рендер на GPU, параллельный <code>CopyFile2</code> и атомарные операции метаданных NTFS.</p>

<br>

<div align="center">
  <a href="https://atlasnative.com/benchmarks"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/stats-dark.svg"><source media="(prefers-color-scheme: light)" srcset="../images/readme/stats-light.svg"><img src="../images/readme/stats-dark.svg" alt="Измеренные показатели запуска Atlas в Windows 11 и сравнение с Проводником Windows" width="100%"></picture></a>
</div>

<br>

<details>
<summary>Методика и подробные цифры (Windows 11)</summary>

<br>

<p>Медианы по 3–5 запускам в <strong>Windows 11</strong> (<code>AMD Ryzen 7 5800X</code>, <code>NVIDIA GeForce RTX 3070</code>, локальный NVMe SSD, сборка release-perf). Полный отчёт: <a href="https://atlasnative.com/benchmarks">atlasnative.com/benchmarks</a>.</p>

| Операция | Atlas | Проводник Windows | Ускорение |
|---|---:|---:|---:|
| Тёплое открытие окна (первый кадр / окно) | **53 мс** / **97 мс** | — | ~100 мс всего |
| Холодный запуск (WARP → переключение на GPU) | **155 мс** | — | 161 мс с превью |
| Перечисление ядра (100 000 файлов, `NtQueryDirectoryFile`) | **37 мс** | — | — |
| Открыть и отсортировать папку из 100 000 файлов | **48 мс** | 5 000 мс+ | **в 100×+ быстрее** |
| Перемещение в пределах тома (128 МиБ, NTFS) | **0,45 мс** (`<1 мс`) | 12,6 мс | **в 28× быстрее** |
| Копирование 2 000 файлов по 4 КиБ (`CopyFile2`) | **356 мс** | 1 979 мс | **в 5,6× быстрее** |
| Быстрое удаление навсегда (2 000 файлов) | **119 мс** | 617 мс | **в 5,2× быстрее** |
| Копирование файла 128 МиБ (`3 360 МиБ/с`) | **38 мс** | 67 мс | **в 1,8× быстрее** |

</details>

<br>

## Возможности

<table>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-views-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-views-light.webp"><img src="../images/readme/render-views-dark.webp" alt="Пять видов для каждой панели" width="100%"></picture>
<p><strong>Пять видов для каждой панели</strong><br>Сетка, Список, Таблица, Колонки Миллера и Дерево — каждая вкладка и разделённая панель запоминает свой вид.</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-tabs-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-tabs-light.webp"><img src="../images/readme/render-tabs-dark.webp" alt="Вкладки, сплиты и восстановление сессии" width="100%"></picture>
<p><strong>Вкладки, сплиты и восстановление сессии</strong><br>Перетащите вкладку для горизонтального или вертикального разделения. Открытые вкладки, разметка панелей и пути автоматически сохраняются и восстанавливаются при перезапуске (<kbd>Ctrl+Shift+T</kbd> возвращает закрытые вкладки).</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-search-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-search-light.webp"><img src="../images/readme/render-search-dark.webp" alt="Мгновенный нечёткий поиск" width="100%"></picture>
<p><strong>Мгновенный нечёткий поиск</strong><br>Фоновая индексация находит файлы среди миллионов путей за ~9 мс с живым превью и переходом к папкам <kbd>Ctrl+K</kbd>.</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-convert-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-convert-light.webp"><img src="../images/readme/render-convert-dark.webp" alt="Офлайн-конвертация форматов" width="100%"></picture>
<p><strong>Офлайн-конвертация форматов</strong><br>Конвертируйте изображения, видео, аудио и документы локально через радиальное меню без отправки в сеть.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-menus-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-menus-light.webp"><img src="../images/readme/render-menus-dark.webp" alt="Палитра команд и меню с поиском" width="100%"></picture>
<p><strong>Палитра команд и меню с поиском</strong><br>Фильтруйте любые действия и горячие клавиши через <kbd>Ctrl+Shift+P</kbd> или правый клик с мгновенным поиском и расширениями Windows.</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-archives-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-archives-light.webp"><img src="../images/readme/render-archives-dark.webp" alt="Архивы как обычные папки" width="100%"></picture>
<p><strong>Архивы как обычные папки</strong><br>Просматривайте, ищите и открывайте превью внутри ZIP, RAR, 7Z, TAR и ISO без предварительной распаковки.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-preview-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-preview-light.webp"><img src="../images/readme/render-preview-dark.webp" alt="Быстрый просмотр и Drop Zone" width="100%"></picture>
<p><strong>Быстрый просмотр и Drop Zone</strong><br>Нажмите <kbd>Space</kbd> для превью изображений, PDF, Office, медиа и кода. Оставляйте файлы в Drop Zone, свободно переходя по другим папкам.</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-storage-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-storage-light.webp"><img src="../images/readme/render-storage-dark.webp" alt="Анализ диска и безопасная очистка" width="100%"></picture>
<p><strong>Анализ диска и безопасная очистка</strong><br>Узнайте, чем занят каждый диск, на интерактивной карте и освободите гигабайты за один проход.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-network-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-network-light.webp"><img src="../images/readme/render-network-dark.webp" alt="Облако, NAS и личный сейф" width="100%"></picture>
<p><strong>Облако, NAS и личный сейф</strong><br>Подключайте Google Drive, OneDrive, Dropbox, SMB, SFTP, FTP и WebDAV в одной панели и защищайте личные папки паролем.</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-themes-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-themes-light.webp"><img src="../images/readme/render-themes-dark.webp" alt="Живые светлая и тёмная темы" width="100%"></picture>
<p><strong>Живые светлая и тёмная темы</strong><br>Переключайте встроенные темы Light, Dark, Nord, Dracula и Rose Pine с мгновенным превью и наборами иконок VS Code.</p>
</td>
</tr>
</table>

<details>
<summary>Скриншоты из Windows 11 (2560×1440)</summary>

<br>

<table>
<tr>
<td width="50%"><img src="../images/screenshots/atlas-store-01-split.png" alt="Split panes and tabs" width="100%"></td>
<td width="50%"><img src="../images/screenshots/atlas-store-02-search.png" alt="Subfolder search with PDF preview" width="100%"></td>
</tr>
<tr>
<td width="50%"><img src="../images/screenshots/atlas-store-03-preview-img.png" alt="Image preview pane" width="100%"></td>
<td width="50%"><img src="../images/screenshots/atlas-store-04-convert.png" alt="Radial local format converter" width="100%"></td>
</tr>
<tr>
<td width="50%"><img src="../images/screenshots/atlas-store-05-palette.png" alt="Command palette" width="100%"></td>
<td width="50%"><img src="../images/screenshots/atlas-store-06-tree.png" alt="Tree view" width="100%"></td>
</tr>
<tr>
<td width="50%"><img src="../images/screenshots/atlas-store-07-archive.png" alt="Archive browsing" width="100%"></td>
<td width="50%"><img src="../images/screenshots/atlas-store-08-cloud.png" alt="Cloud and server connections" width="100%"></td>
</tr>
<tr>
<td width="50%"><img src="../images/screenshots/atlas-store-09-theme.png" alt="Light and dark themes" width="100%"></td>
<td width="50%"><img src="../images/screenshots/atlas-store-10-settings.png" alt="Settings and Win+E integration" width="100%"></td>
</tr>
</table>

</details>

<br>

## Установка

### Windows 10 / 11

- **Microsoft Store (рекомендуется):** [Установить Atlas из Microsoft Store](https://apps.microsoft.com/detail/9MX95D1GDMR3) — бесплатно, с автообновлениями и опциональной интеграцией <kbd>Win+E</kbd>, аккуратно возвращающей Проводник при удалении.

### Linux (`x86_64`)

Подписанные нативные репозитории для APT, DNF, Pacman и Zypper, а также AUR, AppImage и Nix:

```bash
# Универсальный установщик (APT · DNF · Pacman · Zypper)
curl -fsSL https://neondeex.github.io/atlas-filemanager/install-linux.sh | sudo bash
```

```bash
# Arch Linux (AUR)
paru -S atlas-filemanager-bin
```

- **AppImage и архивы:** [GitHub Releases](https://github.com/neondeex/atlas-filemanager/releases/latest)
- **Подписанные репозитории и GPG:** [neondeex.github.io/atlas-filemanager](https://neondeex.github.io/atlas-filemanager/)
- **Nix:** `flake.nix` включён в корень репозитория.

> **Платформы:** Windows 10/11 и Linux уже доступны; macOS в планах.
>
> **Бесплатно и с открытым кодом:** Atlas бесплатен без учётной записи. Опциональная разовая **Founding License** расширяет лимиты и поддерживает независимую разработку — [atlasnative.com/#pricing](https://atlasnative.com/#pricing).

<br>

## Горячие клавиши

Любое сочетание можно найти и переназначить в Настройках (<kbd>Ctrl+,</kbd>).

| Сочетание | Действие |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd> | Палитра команд |
| <kbd>Ctrl</kbd>+<kbd>K</kbd> | Перейти к папке (нечёткий поиск) |
| <kbd>Ctrl</kbd>+<kbd>L</kbd> | Фокус на адресной строке |
| <kbd>Ctrl</kbd>+<kbd>T</kbd> / <kbd>Ctrl</kbd>+<kbd>W</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>T</kbd> | Новая / закрыть / вернуть вкладку |
| <kbd>Ctrl</kbd>+<kbd>Tab</kbd>, <kbd>Ctrl</kbd>+<kbd>1</kbd>–<kbd>9</kbd> | Переключение вкладок |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd> / <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd> | Разделить горизонтально / вертикально |
| <kbd>F6</kbd>, <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>←</kbd><kbd>→</kbd><kbd>↑</kbd><kbd>↓</kbd> | Переместить фокус между панелями |
| <kbd>Alt</kbd>+<kbd>←</kbd> / <kbd>Alt</kbd>+<kbd>→</kbd> / <kbd>Alt</kbd>+<kbd>↑</kbd> | Назад / вперёд / родительская папка |
| <kbd>Ctrl</kbd>+<kbd>F</kbd>, <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F</kbd> | Фильтр папки / поиск в подпапках |
| <kbd>Space</kbd>, <kbd>Ctrl</kbd>+<kbd>I</kbd> | Быстрый просмотр / инспектор |
| <kbd>F2</kbd> | Переименование / пакетное переименование |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd> | Отменить / повторить операцию |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>C</kbd> | Локальный конвертер форматов |
| <kbd>Ctrl</kbd>+<kbd>,</kbd> | Настройки |

<br>

## Сборка из исходного кода

**Требования:** [Rust](https://rustup.rs/) (версия toolchain закреплена в [`rust-toolchain.toml`](../../rust-toolchain.toml) и выбирается `cargo` автоматически).

- **Windows 10/11:** Visual Studio Build Tools (MSVC + Windows SDK).
- **Linux:** `clang`, `pkg-config`, Vulkan, X11/Wayland, OpenSSL, ALSA, Fontconfig, bzip2, lzma и dev-пакеты `ffmpeg` (см. [`.github/workflows/ci.yml`](../../.github/workflows/ci.yml)).

```bash
git clone https://github.com/neondeex/atlas-filemanager.git
cd atlas-filemanager

cargo run --release          # собрать и запустить Atlas
cargo check --workspace      # проверить типы всего workspace
cargo test --workspace       # запустить все тесты
```

Первая сборка компилирует GPUI и занимает несколько минут. Алиасы находятся в [`.cargo/config.toml`](../../.cargo/config.toml). О лимитах Free-версии см. [Build editions](../../docs/build-editions.md).

<br>

## Структура проекта

| Путь | Назначение |
|---|---|
| `crates/atlas-model` | Общие типы данных, настройки и состояние приложения |
| `crates/atlas-core` | Файловая система, поиск, превью, локальная конвертация, архивы, облако и сеть |
| `crates/atlas-ui` | Интерфейс GPUI: режимы просмотра, оверлеи, drag & drop, темы и локализация |
| `crates/atlas-win-space` | Анализатор дискового пространства и очистка для Windows |
| `crates/atlas-search-service` | Фоновая служба индексированного поиска |
| `extensions/` | Официальные декларативные и sidecar-расширения (иконки, миниатюры, Pandoc, Opus, облако) |
| `vendor/` | Патченные форки GPUI и `gpui-component` (Apache-2.0) |
| `docs/` | Руководства по архитектуре, редакциям сборки и SDK расширений |

Правила зависимостей крейтов описаны в [ARCHITECTURE.md](../../ARCHITECTURE.md), создание расширений — в [docs/extensions.md](../../docs/extensions.md).

<br>

## Участие в разработке

Баг-репорты, переводы и pull request приветствуются.

- Перед созданием PR ознакомьтесь с [CONTRIBUTING.md](../../CONTRIBUTING.md) и [Кодексом поведения](../../CODE_OF_CONDUCT.md).
- Открывайте [issue](https://github.com/neondeex/atlas-filemanager/issues) для сообщений об ошибках и предложений.
- Присоединяйтесь к [Discord](https://discord.gg/aeAvQ27bgG) для обсуждений и голосования по дорожной карте.
- Об уязвимостях безопасности сообщайте согласно [SECURITY.md](../../SECURITY.md).

## License

Atlas распространяется под лицензией **[GNU AGPL v3.0 или новее](../../LICENSE)**. Сторонние компоненты сохраняют свои лицензии; см. [NOTICE](../../NOTICE) и [`legal/THIRD-PARTY-NOTICES.txt`](../../legal/THIRD-PARTY-NOTICES.txt).

Название и логотип Atlas не подпадают под лицензию AGPL.
