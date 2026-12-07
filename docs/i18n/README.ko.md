<div align="center">
  <a href="https://atlasnative.com"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/hero-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/hero-light.webp"><img src="../images/readme/hero-dark.webp" alt="Atlas 파일 관리자 창" width="100%"></picture></a>
  <br>
  <h3>생각의 속도로 동작하는 파일 관리자.</h3>
  <p>네이티브, GPU 가속, 로컬 우선 — Windows와 Linux를 위해 Rust와 GPUI로 제작되었습니다.</p>
  <p><sub><a href="../../README.md">English</a> · <a href="README.es.md">Español</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <b>한국어</b> · <a href="README.de.md">Deutsch</a> · <a href="README.fr.md">Français</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.ru.md">Русский</a></sub></p>
  <p>
    <a href="https://apps.microsoft.com/detail/9MX95D1GDMR3">Microsoft Store</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="#설치">Linux</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="https://atlasnative.com">웹사이트</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="https://atlasnative.com/benchmarks">벤치마크</a>
    &nbsp;&nbsp;·&nbsp;&nbsp;
    <a href="https://discord.gg/aeAvQ27bgG">Discord</a>
  </p>
</div>

<br>

## 티저

<div align="center">
  <a href="https://atlasnative.com/media/atlas-teaser.mp4"><img src="../images/readme/teaser.webp" alt="Atlas 티저 영상" width="100%"></a>
  <p><sub>사운드 포함 전체 2:28 티저: <a href="https://atlasnative.com/media/atlas-teaser.mp4">1080p60 MP4</a> · <a href="https://atlasnative.com">atlasnative.com</a></sub></p>
</div>

<br>

## 성능

<p>네이티브 OS 프리미티브 기반 — <code>NtQueryDirectoryFile</code> 커널 열거, O(1) 가상화 GPU 렌더링, 병렬 <code>CopyFile2</code>, 원자적 NTFS 메타데이터 연산.</p>

<br>

<div align="center">
  <a href="https://atlasnative.com/benchmarks"><picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/stats-dark.svg"><source media="(prefers-color-scheme: light)" srcset="../images/readme/stats-light.svg"><img src="../images/readme/stats-dark.svg" alt="Windows 11에서 측정한 Atlas 시작 속도 및 파일 탐색기 비교 벤치마크" width="100%"></picture></a>
</div>

<br>

<details>
<summary>측정 방법 및 세부 수치 (Windows 11)</summary>

<br>

<p><strong>Windows 11</strong>에서 3–5회 측정한 중앙값입니다 (<code>AMD Ryzen 7 5800X</code>, <code>NVIDIA GeForce RTX 3070</code>, 로컬 NVMe SSD, release-perf 빌드). 전체 리포트: <a href="https://atlasnative.com/benchmarks">atlasnative.com/benchmarks</a>.</p>

| 작업 | Atlas | Windows 탐색기 | 배수 |
|---|---:|---:|---:|
| 웜 창 열기 (첫 렌더링 / 전체 창) | **53 ms** / **97 ms** | — | 총 ~100 ms |
| 콜드 실행 (WARP 빠른 시작 → GPU 전환) | **155 ms** | — | 미리보기 포함 161 ms |
| 커널 열거 (100,000개 파일, `NtQueryDirectoryFile`) | **37 ms** | — | — |
| 100,000개 파일 폴더 열기 및 정렬 | **48 ms** | 5,000 ms+ | **100×+ 빠름** |
| 동일 볼륨 이동 (128 MiB NTFS 메타데이터) | **0.45 ms** (`<1 ms`) | 12.6 ms | **28× 빠름** |
| 4 KiB 소형 파일 2,000개 복사 (병렬 `CopyFile2`) | **356 ms** | 1,979 ms | **5.6× 빠름** |
| 빠른 영구 삭제 (2,000개 파일, 병렬) | **119 ms** | 617 ms | **5.2× 빠름** |
| 128 MiB 단일 파일 복사 (`3,360 MiB/s`) | **38 ms** | 67 ms | **1.8× 빠름** |

</details>

<br>

## 기능

<table>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-views-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-views-light.webp"><img src="../images/readme/render-views-dark.webp" alt="패널별 5가지 보기" width="100%"></picture>
<p><strong>패널별 5가지 보기</strong><br>그리드, 목록, 자세히, 밀러 열, 트리 보기를 전환하며 각 탭과 분할 패널이 레이아웃을 개별 기억합니다.</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-tabs-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-tabs-light.webp"><img src="../images/readme/render-tabs-dark.webp" alt="탭, 분할 패널 및 세션 자동 복원" width="100%"></picture>
<p><strong>탭, 분할 패널 및 세션 자동 복원</strong><br>탭을 끌어 수평·수직으로 분할할 수 있습니다. 열려 있던 탭, 분할 레이아웃, 경로가 재실행 시 자동으로 저장·복원됩니다 (<kbd>Ctrl+Shift+T</kbd>로 닫은 탭 다시 열기 지원).</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-search-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-search-light.webp"><img src="../images/readme/render-search-dark.webp" alt="즉시 퍼지 검색" width="100%"></picture>
<p><strong>즉시 퍼지 검색</strong><br>백그라운드 인덱싱으로 수백만 경로를 ~9 ms 내에 검색하며 실시간 인라인 미리보기와 <kbd>Ctrl+K</kbd> 폴더 점프를 제공합니다.</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-convert-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-convert-light.webp"><img src="../images/readme/render-convert-dark.webp" alt="오프라인 로컬 포맷 변환" width="100%"></picture>
<p><strong>오프라인 로컬 포맷 변환</strong><br>방사형 휠에서 이미지, 영상, 오디오, 문서를 외부 업로드 없이 로컬에서 즉시 변환합니다.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-menus-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-menus-light.webp"><img src="../images/readme/render-menus-dark.webp" alt="명령 팔레트 및 검색 가능한 메뉴" width="100%"></picture>
<p><strong>명령 팔레트 및 검색 가능한 메뉴</strong><br><kbd>Ctrl+Shift+P</kbd>로 모든 작업과 단축키를 필터링하거나 우클릭 후 바로 입력해 Windows 셸 확장까지 검색합니다.</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-archives-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-archives-light.webp"><img src="../images/readme/render-archives-dark.webp" alt="압축 파일을 폴더처럼 탐색" width="100%"></picture>
<p><strong>압축 파일을 폴더처럼 탐색</strong><br>압축을 풀지 않고 ZIP, RAR, 7Z, TAR, ISO 내부를 바로 탐색, 검색, 미리보기합니다.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-preview-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-preview-light.webp"><img src="../images/readme/render-preview-dark.webp" alt="빠른 미리보기 및 드롭 존" width="100%"></picture>
<p><strong>빠른 미리보기 및 드롭 존</strong><br><kbd>Space</kbd>로 이미지, PDF, Office 문서, 미디어, 코드를 즉시 미리 보고, Drop Zone에 파일을 잠시 보관한 채 다른 폴더로 이동할 수 있습니다.</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-storage-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-storage-light.webp"><img src="../images/readme/render-storage-dark.webp" alt="디스크 공간 분석 및 안전한 정리" width="100%"></picture>
<p><strong>디스크 공간 분석 및 안전한 정리</strong><br>인터랙티브 트리맵으로 드라이브 사용량을 한눈에 확인하고 기가바이트 단위의 공간을 안전하게 확보합니다.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-network-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-network-light.webp"><img src="../images/readme/render-network-dark.webp" alt="클라우드, NAS 및 암호 잠금 폴더" width="100%"></picture>
<p><strong>클라우드, NAS 및 암호 잠금 폴더</strong><br>Google Drive, OneDrive, Dropbox, SMB, SFTP, FTP, WebDAV를 한 사이드바에 마운트하고 민감한 폴더를 암호로 잠급니다.</p>
</td>
<td width="50%" valign="top">
<picture><source media="(prefers-color-scheme: dark)" srcset="../images/readme/render-themes-dark.webp"><source media="(prefers-color-scheme: light)" srcset="../images/readme/render-themes-light.webp"><img src="../images/readme/render-themes-dark.webp" alt="실시간 라이트 & 다크 테마" width="100%"></picture>
<p><strong>실시간 라이트 & 다크 테마</strong><br>기본 내장 Light, Dark, Nord, Dracula, Rose Pine 테마를 실시간 미리보기로 전환하며 VS Code 아이콘 팩을 지원합니다.</p>
</td>
</tr>
</table>

<details>
<summary>Windows 11 실제 스크린샷 (2560×1440)</summary>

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

## 설치

### Windows 10 / 11

- **Microsoft Store (권장):** [Microsoft Store에서 Atlas 받기](https://apps.microsoft.com/detail/9MX95D1GDMR3) — 무료·자동 업데이트. 선택적 <kbd>Win+E</kbd> 통합은 제거 시 파일 탐색기를 깔끔하게 복원합니다.

### Linux (`x86_64`)

서명된 APT, DNF, Pacman, Zypper 네이티브 저장소 및 AUR, AppImage, Nix 지원:

```bash
# 통합 설치 스크립트 (APT · DNF · Pacman · Zypper)
curl -fsSL https://neondeex.github.io/atlas-filemanager/install-linux.sh | sudo bash
```

```bash
# Arch Linux (AUR)
paru -S atlas-filemanager-bin
```

- **AppImage 및 아카이브:** [GitHub Releases](https://github.com/neondeex/atlas-filemanager/releases/latest)
- **서명된 저장소 및 GPG:** [neondeex.github.io/atlas-filemanager](https://neondeex.github.io/atlas-filemanager/)
- **Nix:** 저장소 루트에 `flake.nix`가 포함되어 있습니다.

> **지원 플랫폼:** Windows 10/11과 Linux에서 사용 가능하며 macOS는 예정되어 있습니다.
>
> **무료 오픈 소스:** 계정 없이 무료로 사용할 수 있습니다. 선택적 일회성 **Founding License**로 제한을 확장하고 독립 개발을 후원할 수 있습니다 — [atlasnative.com/#pricing](https://atlasnative.com/#pricing).

<br>

## 키보드 단축키

모든 단축키는 설정(<kbd>Ctrl+,</kbd>)에서 검색하고 재지정할 수 있습니다.

| 단축키 | 동작 |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd> | 명령 팔레트 |
| <kbd>Ctrl</kbd>+<kbd>K</kbd> | 폴더로 이동 (퍼지 점프) |
| <kbd>Ctrl</kbd>+<kbd>L</kbd> | 주소 표시줄 포커스 및 선택 |
| <kbd>Ctrl</kbd>+<kbd>T</kbd> / <kbd>Ctrl</kbd>+<kbd>W</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>T</kbd> | 새 탭 / 닫기 / 다시 열기 |
| <kbd>Ctrl</kbd>+<kbd>Tab</kbd>, <kbd>Ctrl</kbd>+<kbd>1</kbd>–<kbd>9</kbd> | 탭 전환 |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd> / <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd> | 수평 / 수직 분할 |
| <kbd>F6</kbd>, <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>←</kbd><kbd>→</kbd><kbd>↑</kbd><kbd>↓</kbd> | 패널 간 포커스 이동 |
| <kbd>Alt</kbd>+<kbd>←</kbd> / <kbd>Alt</kbd>+<kbd>→</kbd> / <kbd>Alt</kbd>+<kbd>↑</kbd> | 뒤로 / 앞으로 / 상위 폴더 |
| <kbd>Ctrl</kbd>+<kbd>F</kbd>, <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F</kbd> | 폴더 필터 / 하위 폴더 검색 |
| <kbd>Space</kbd>, <kbd>Ctrl</kbd>+<kbd>I</kbd> | 빠른 미리보기 / 인스펙터 |
| <kbd>F2</kbd> | 이름 바꾸기 / 일괄 이름 바꾸기 |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd> | 파일 작업 실행 취소 / 다시 실행 |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>C</kbd> | 로컬 포맷 변환기 |
| <kbd>Ctrl</kbd>+<kbd>,</kbd> | 설정 |

<br>

## 소스에서 빌드

**요구 사항:** [Rust](https://rustup.rs/) (툴체인은 [`rust-toolchain.toml`](../../rust-toolchain.toml)에 고정되어 `cargo`가 자동 선택).

- **Windows 10/11:** Visual Studio Build Tools (MSVC + Windows SDK).
- **Linux:** `clang`, `pkg-config`, Vulkan, X11/Wayland, OpenSSL, ALSA, Fontconfig, bzip2, lzma 및 `ffmpeg` 개발 패키지 ([`.github/workflows/ci.yml`](../../.github/workflows/ci.yml) 참고).

```bash
git clone https://github.com/neondeex/atlas-filemanager.git
cd atlas-filemanager

cargo run --release          # Atlas 빌드 및 실행
cargo check --workspace      # 전체 워크스페이스 타입 검사
cargo test --workspace       # 모든 테스트 실행
```

첫 빌드는 GPUI 컴파일로 몇 분 걸립니다. 유용한 별칭은 [`.cargo/config.toml`](../../.cargo/config.toml)에 있습니다. Free 에디션 제한은 [Build editions](../../docs/build-editions.md)를 참고하세요.

<br>

## 프로젝트 구조

| 경로 | 역할 |
|---|---|
| `crates/atlas-model` | 공유 데이터 타입, 설정 및 앱 상태 |
| `crates/atlas-core` | 파일 시스템, 검색, 미리보기, 로컬 변환, 압축, 클라우드 및 네트워크 |
| `crates/atlas-ui` | GPUI 데스크톱 UI: 보기, 오버레이, 드래그 앤 드롭, 테마 및 현지화 |
| `crates/atlas-win-space` | Windows 디스크 공간 분석 및 정리 엔진 |
| `crates/atlas-search-service` | 백그라운드 색인 검색 서비스 |
| `extensions/` | 공식 선언형 및 사이드카 확장 (아이콘, 썸네일, Pandoc, Opus, 클라우드) |
| `vendor/` | 패치된 GPUI 및 `gpui-component` 포크 (Apache-2.0) |
| `docs/` | 아키텍처 가이드, 빌드 에디션 및 확장 SDK 문서 |

크레이트 의존성 규칙은 [ARCHITECTURE.md](../../ARCHITECTURE.md), 확장 개발은 [docs/extensions.md](../../docs/extensions.md)를 확인하세요.

<br>

## 기여하기

버그 제보, 번역, Pull Request를 환영합니다.

- PR을 열기 전에 [CONTRIBUTING.md](../../CONTRIBUTING.md)와 [행동 강령](../../CODE_OF_CONDUCT.md)을 읽어주세요.
- 버그 제보나 기능 논의는 [issue](https://github.com/neondeex/atlas-filemanager/issues)에 남겨주세요.
- [Discord](https://discord.gg/aeAvQ27bgG)에서 개발자와 소통하고 로드맵에 의견을 남길 수 있습니다.
- 보안 취약점 비공개 제보는 [SECURITY.md](../../SECURITY.md)를 참고하세요.

## License

Atlas는 **[GNU AGPL v3.0 이상](../../LICENSE)** 라이선스를 따릅니다. 서드파티 구성 요소는 각 라이선스를 유지합니다([NOTICE](../../NOTICE), [`legal/THIRD-PARTY-NOTICES.txt`](../../legal/THIRD-PARTY-NOTICES.txt)).

Atlas 이름과 로고는 AGPL 라이선스 적용 대상이 아닙니다.
