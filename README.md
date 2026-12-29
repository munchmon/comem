# CoMem

가볍고 단순한 클립보드 기록 관리자. 복사한 글·이미지·링크를 계속 쌓아 두고, 단축키 팝업에서 찾아 바로 붙여넣는다.
메뉴가 많은 도구의 반대: **단축키로 열고 → 검색하고 → 클릭으로 끝낸다.**

Windows 10/11용. 한국어 · English · 日本語.

<p>
  <img src="docs/images/list.png" width="300" alt="기록 목록">
  <img src="docs/images/dark.png" width="300" alt="다크 테마">
</p>

### 글자 인식 (오프라인)

이미지 속 글자를 PC 안에서 읽어 검색에 쓰고, 버튼 하나로 복사한다.

<p>
  <img src="docs/images/ocr.png" width="300" alt="카드에서 인식한 글자">
  <img src="docs/images/editor-ocr.png" width="520" alt="편집기의 글자 인식">
</p>

### 순서대로 붙여넣기

고른 순서대로 번호가 붙고, `Ctrl+V`를 누를 때마다 다음 항목이 붙는다. 양식 채우기에 좋다.

<p>
  <img src="docs/images/select.png" width="300" alt="여러 개 선택">
  <img src="docs/images/toast-queue.png" width="360" alt="순서대로 붙여넣기 진행">
</p>

### 사진 여러 장 한 번에 저장

여러 장을 골라 `저장`을 누르면 고른 폴더에 하나씩 저장된다 (글은 txt, 이미지는 png).

<p>
  <img src="docs/images/photos.png" width="300" alt="사진 여러 장 선택">
  <img src="docs/images/toast-photos.png" width="360" alt="폴더에 저장 알림">
</p>

## 특징

- **기록:** 글, 이미지, 링크(제목 미리보기). 같은 내용을 다시 복사하면 새로 쌓지 않고 맨 위로
- **찾기:** 내용, `#태그`, 복사한 앱 이름으로 검색. `전체 · 고정 · 이미지 · 링크` 필터
- **붙여넣기:** 카드를 누르면 쓰던 창에 바로 붙여넣기 (설정에서 `복사만`으로 바꿀 수 있음)
- **여러 개:** 골라서 한 번에 붙여넣기, 순서대로 하나씩 붙여넣기, 폴더에 저장 (글은 txt, 이미지는 png)
- **이미지:** 편집기 (펜, 형광펜, 도형, 글자, 모자이크, 자르기), 글자 인식 (오프라인)
- **알림:** 복사할 때 잠깐 뜨는 알림에서 바로 태그 달기 (기본 꺼짐)

## 개인정보

- **모든 기록은 내 PC에만 저장된다.** 서버로 보내지 않는다 (`%APPDATA%\com.copymem.app\`)
- 글자 인식은 PC 안에서만 한다 (PaddleOCR 모델 내장, 안 되면 Windows 내장 OCR)
- 인터넷을 쓰는 곳은 셋뿐이다:
  - **링크 미리보기:** 주소를 복사했을 때 그 사이트에 접속해 제목만 가져온다 (설정에서 끌 수 있음)
  - **자동 업데이트:** 새 버전이 있는지 확인한다 (설정에서 끌 수 있음)
  - **의견 보내기:** 직접 보낼 때만. 쓴 글만 익명으로 보내고 이름·기기 정보·IP는 남지 않는다 ([docs/FEEDBACK.md](docs/FEEDBACK.md))

## 설치

[Releases](../../releases)에서 `CoMem_x.y.z_x64-setup.exe`를 받아 실행한다. 관리자 권한은 필요 없고, 이후 업데이트는 자동이다.

## 사용법

| 동작 | 방법 |
|---|---|
| 팝업 열기 | `Ctrl+Shift+V` (설정에서 바꿀 수 있음), 트레이 아이콘 더블클릭 |
| 붙여넣기 | 카드 클릭 |
| 복사만 | `Ctrl+C` 또는 카드의 복사 버튼 |
| 여러 개 선택 | `Space`, `Ctrl+클릭`, `Shift+클릭`(범위) |
| 필터 전환 | `Tab` |
| 태그 | `Ctrl+T`, 검색창에 `#태그` |
| 삭제 | `Ctrl+D` |
| 닫기 | 오른쪽 위 X (닫아도 트레이에서 계속 기록, 완전 종료는 트레이 메뉴) |

기록은 설정한 기간(7일 / 30일 / 90일 / 계속)만큼 보관하고, 고정한 항목은 항상 남는다.

## 직접 빌드하기

준비물: [Rust](https://rustup.rs), Node.js 18+, C++ 도구가 있는 Visual Studio 또는 Build Tools, WebView2 ([Tauri 사전 요구 사항](https://v2.tauri.app/start/prerequisites/))

```powershell
npm install
powershell -File scripts\redist.ps1   # Visual C++ 런타임 DLL 복사 (처음 한 번)
npm run dev                            # 개발 실행
npm run build                          # 설치 파일
```

- 화면만 볼 때: `src` 폴더에서 `python -m http.server` 후 `index.html`을 열면 가짜 데이터(`mock.js`)로 동작한다
- 배포와 자동 업데이트: [docs/UPDATE.md](docs/UPDATE.md)
- 구조와 코드 규칙: [CLAUDE.md](CLAUDE.md), 계획: [ROADMAP.md](ROADMAP.md)

## 기여

혼자 만드는 프로젝트라 **코드 기여(Pull Request)는 받지 않는다.** 버그 제보와 의견은 [Issues](../../issues)나 앱의 `의견 보내기`로 언제든 환영한다.

## 라이선스

[GPL-3.0-or-later](LICENSE). 함께 배포하는 오픈소스(PaddleOCR 모델 Apache-2.0 등)는 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

---

## English

CoMem is a lightweight clipboard history manager for Windows: open it with a hotkey, search, click to paste.
It keeps text, images and links; supports tags, multi-select paste, saving to a folder, an image editor and offline OCR.
**Your history never leaves your PC.** The only network use is link title previews and update checks (both can be turned off),
and anonymous feedback when you choose to send it (text only).

Download the installer from [Releases](../../releases). Licensed under GPL-3.0-or-later. Pull requests are not accepted, but issues and feedback are welcome.
