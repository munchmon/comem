# copymem

가볍고 단순한 클립보드 기록 관리자. 복사한 텍스트·이미지·링크를 계속 쌓아 두고, 단축키 팝업에서 검색해 바로 붙여넣는다.
CopyQ처럼 메뉴가 많은 도구의 반대: **단축키로 열고 → 검색하고 → 클릭으로 끝낸다.**

## 기술 구성

- Tauri 2 (Rust) + 순수 HTML/CSS/JS. 프론트엔드 빌드 도구 없음 (`src/`가 그대로 `frontendDist`)
- 저장: SQLite (`rusqlite`, bundled) — 앱 데이터 폴더 `com.copymem.app/copymem.db`, 이미지 원본은 `images/{id}.png`
- 클립보드: `arboard`(읽기/쓰기) + `clipboard-master`(변경 감지), 자동 붙여넣기: `enigo`
- 전역 단축키: `tauri-plugin-global-shortcut` (기본 `Ctrl+Shift+V`, macOS `Cmd+Shift+V`)
- 자동 업데이트: `tauri-plugin-updater` (Rust 쪽에서만 호출). 서명·배포 절차는 `docs/UPDATE.md`

## 파일 구조

```
src/
  index.html, main.js     메인 팝업 (카드 목록, 검색, 필터 칩, 여러 개 선택 막대, 설정 화면)
  toast.html, toast.js    우측 하단 복사 알림 + 순차 붙여넣기 진행 표시 (별도 창 "toast", 알림이 꺼져 있으면 쓸 때만 만들고 숨기면 없앰)
  editor.html, editor.js  이미지 편집기 (창 "editor-{id}", 편집 결과는 새 항목으로 저장)
  style.css               공통 디자인 토큰 (모든 창이 공유), toast.css / editor.css 는 창별
  icons.js                인라인 SVG 아이콘 (icon(), iconButton())
  i18n.js                 화면 언어 ko/en/ja. 한국어 문구가 열쇠: t("저장"), t("{n}개 선택", {n}). HTML의 한국어는 applyI18n()이 바꿈
  mock.js                 Tauri 밖(브라우저)에서 열면 가짜 백엔드로 동작. Tauri 안에서는 아무 일도 안 함
src-tauri/src/
  lib.rs   창 표시/숨김, 단축키, 트레이, 토스트, Tauri 명령
  clip.rs  클립보드 감시 스레드, 이미지 썸네일, 클립보드에 다시 쓰기
  db.rs    SQLite 스키마/검색/태그/설정/보관 한도
  ocr.rs   이미지 글자 인식: PaddleOCR(ONNX Runtime) → 실패하면 Windows.Media.Ocr. 모두 오프라인
src-tauri/resources/ocr/  PaddleOCR 모델 (PP-OCRv5 mobile 검출 det.onnx + 한국어 인식 rec.onnx + dict.txt, Apache-2.0 — LICENSE.txt 함께 배포)
src-tauri/redist/         ONNX Runtime이 쓰는 Visual C++ 런타임 DLL (저장소에 없음. scripts/redist.ps1이 Visual Studio에서 복사, 설치 시 copymem.exe 옆에 둠)
README.md, README.ko.md   소개 (영어가 기본, 한국어는 .ko.md). 기능·단축키·설정이 바뀌면 두 언어를 함께 고친다
docs/GUIDE.md             사용 안내서, docs/BUILD.md 직접 빌드 (둘 다 .ko.md와 짝)
docs/demo/                README의 움직이는 데모 (scripts/demo/record.py로 실제 앱을 녹화)
CHANGELOG.md, SECURITY.md 버전별 변경, 보안 제보 (한 파일에 영어·한국어)
docs/UPDATE.md            자동 업데이트, 서명 키, latest.json, 배포 절차
docs/FEEDBACK.md          익명 의견 보내기 (보내는 것, 받는 서버 server/feedback/)
docs/SYNC.md              안드로이드 연동 설계 (아직 구현 전)
scripts/redist.ps1        Visual C++ 런타임 DLL을 src-tauri/redist/로 복사 (dev/build 전에 한 번, release.ps1은 자동)
src-tauri/local.conf.json 서명 키 없이 직접 빌드할 때 쓰는 설정 (이름·데이터 폴더가 다르고 자동 업데이트 없음)
scripts/release.ps1       서명된 설치 파일 + latest.json 만들기
scripts/third_party.py    THIRD_PARTY_NOTICES.md 다시 만들기 (의존성이 바뀌면 실행. 머리말은 scripts/third_party_header.md)
THIRD_PARTY_NOTICES.md    오픈소스 라이선스 고지. 설치 폴더에 THIRD_PARTY_NOTICES.txt로 들어가고 설정 맨 아래 링크로 연다
ROADMAP.md    기능 계획과 진행 상황
```

## 실행

```bash
npm install
powershell -File scripts/redist.ps1   # Visual C++ 런타임 DLL 복사 (처음 한 번)
npm run dev        # 개발 실행
npm run build      # 설치 파일
```

UI만 볼 때: `cd src && python3 -m http.server` 후 `index.html`, `toast.html?demo=text|image|link|queue|merged|saved`, `editor.html?id=3`.

Windows 빌드: ONNX Runtime 미리 빌드본은 DirectML과 함께 컴파일되어 있어 `build.rs`에서 DirectML/d3d12/dxgi를 지연 로드한다.
글자 인식 확인: `COPYMEM_OCR_SAMPLE=<png> cargo test ocr -- --ignored --nocapture` (PaddleOCR와 Windows OCR 결과를 나란히 출력).

Linux에서 테스트할 때 `clipboard-master`는 `XDG_SESSION_TYPE`이 있어야 동작한다 (X11 권장, Wayland는 감시/자동 붙여넣기 제약).

## 사용자가 정한 디자인 원칙 (지킬 것)

- 최대한 깔끔하고 직관적으로. 기능은 평소 숨어 있다가 필요할 때만 보이게
- UI 문구는 한국어로 짧게 쓰고 `t()`로 감싼 뒤 `i18n.js` 사전에 영어·일본어를 함께 넣는다 (HTML에 적은 문구도 사전에 넣기)
- 카드: 둥근 회색 카드, **맨 위에 날짜·시각**(`오늘 07:46:16`, `어제 …`, `9월 17일 (목) …`), 오른쪽 위에 출처 앱, 그 아래 내용, 맨 아래 아이콘 버튼 줄 (왼쪽 ⊕ 선택, 오른쪽 기능들). 머티리얼 3 느낌의 참고 디자인을 따름
- **글자 수, 이미지 크기, 순번 배지는 표시하지 않는다**
- 팝업 단축키: Space 선택, Ctrl+클릭 하나씩 더 선택, Shift+클릭 범위 선택 (Ctrl·Shift를 누르고 있는 동안 고르는 방법을 화면 가운데에 안내), Ctrl+C 복사만, Ctrl+T 태그, Ctrl+D 삭제 (한 손으로 누르기 힘든 Ctrl+P 고정은 두지 않음), Tab 필터. Enter·1~9 붙여넣기는 두지 않는다
- 상단 칩은 `전체 · 고정 · 이미지 · 링크`만. **출처 앱 칩은 두지 않고 검색창에서 앱 이름으로 찾는다**
- 여러 개 선택하면 ⊕ 자리에 보라색 원 + 선택 순서 번호
- 앱 이름은 화면에서 `CoMem`으로 쓴다 (코드·폴더·식별자는 `copymem`)
- 토스트 상단에는 로고(`src/logo.png`) + 글자 로고(`src/wordmark.png`, 테마 글자색으로 칠함)만 (떠 있는 동안 연달아 복사하면 개수 배지 `3개`). "복사됨" 문구, 시각, 글자 수 없음. 태그 입력칸은 처음부터 보임
- 같은 내용을 다시 복사하면 새로 쌓지 않고 맨 위로 올림. 단 copymem에서 붙여넣은 항목은 순서를 바꾸지 않는다

## 코드 관례

- 주석은 한국어, 필요한 곳에만 짧게
- 프론트엔드는 프레임워크 없이 DOM 직접 생성 (`el()`, `icon()`, `iconButton()`)
- 색은 반드시 `style.css`의 토큰(`--card`, `--accent` …)으로. 테마는 파랑(기본, `light`)과 다크 두 가지: 설정 `theme` → `html[data-theme="dark"]`. 팝업·토스트·편집기가 모두 따른다
- 새 백엔드 명령을 만들면 `mock.js`에도 같은 이름으로 가짜 구현을 넣어 브라우저 미리보기가 계속 동작하게 한다

## 백엔드 명령 계약

이미 구현됨: `list_items(query, filter, offset)`, `use_item(id, paste)` (붙여넣었으면 `true`), `toggle_pin(id)`, `delete_item(id)`,
`get_item(id)`, `set_tags(id, tags)`, `all_tags()`, `hide_window()`, `hide_toast()`, `focus_toast()`(태그 입력칸을 누를 때만 토스트에 포커스), `toast_ready()`(토스트 페이지가 열리면 부름. 창이 만들어지는 동안 쌓인 `{event, payload}` 목록 반환), `open_url({url})`,
`get_settings()` / `set_settings({settings})` (바뀐 값만 보냄. 단축키 재등록·보관 기간 정리·토스트 위치·자동 실행·항상 위 반영),
`open_editor({id})` / `get_image({id})` / `save_edited_image({id, dataUrl, keepOpen})` / `close_editor()` (편집기 Ctrl+C는 `keepOpen`으로 복사만 하고 안내, Esc는 자르기 → 글자 인식 패널 → 편집기 순서로 닫음. 편집 결과를 클립보드에 올리면 감시 스레드가 새 항목으로 기록, 원본은 그대로),
`ocr_item({id})` (PaddleOCR로 인식, 안 되면 Windows 내장 OCR. 결과는 항목 필드 `ocr`에 저장되어 검색 대상),
`save_image({id, name})` (name은 기본 파일 이름. 저장 대화상자에서 이름·위치를 골라 원본 복사, 경로 반환. 취소하면 `null`),
`save_png({dataUrl, name})` (편집기 "저장": 지금 그린 결과를 파일로, 취소하면 `null`),
`save_items({files: [{id, name}]})` (여러 개 선택 "저장": 폴더를 골라 글은 `name.txt`, 이미지는 `name.png`로 하나씩. 같은 이름이면 `_2`… 저장한 개수, 취소하면 `null`. 저장되면 팝업은 선택을 풀고, 결과는 토스트 `saved` `{folder, texts, images, links}` 한 문장 + 폴더 열기 버튼) / `open_saved_folder()` (방금 저장한 폴더를 탐색기로),
`send_feedback({text})` (설정 "의견 보내기": 100글자까지, 글만 익명으로 `FEEDBACK_URL`에 보냄. 받는 쪽은 `server/feedback/`, 읽기는 `docs/FEEDBACK.md`),
`open_licenses()` (설치 폴더의 THIRD_PARTY_NOTICES.txt를 기본 앱으로),
`clear_history()` (고정하지 않은 항목 전체 삭제, 지운 개수 반환),
`check_update()` (새 버전 번호, 최신이면 `null`) / `install_update()` (받아서 설치 후 다시 시작). 설정 `autoUpdate`(기본 켬)면 시작 30초 뒤·6시간마다 자동 설치. 현재 버전은 `window.__TAURI__.app.getVersion()`, 설정 맨 아래에 표시,
`merge_paste({ids, separator})` (선택 순서대로 글·이미지를 하나로 합쳐 클립보드에만 올림. 이미지가 섞이면 HTML + 글만 이은 텍스트. 포커스를 바꾸거나 붙여넣지 않고 토스트 `merged` `{texts, images}`로 알림. 사용자가 원하는 곳에서 Ctrl+V),
`start_queue({ids})` / `stop_queue()` (진행 중에만 Ctrl+V를 전역 단축키로 가로채 누를 때마다 다음 항목을 붙여넣음. 토스트 창에 `queue` 이벤트 `{index, total, next}`, 끝나면 `null`).
- 팝업은 닫기(X) 버튼으로만 닫힌다 (Esc·붙여넣기·다른 곳 클릭으로는 안 닫힘, 단축키는 앞으로 가져오기만). 열려 있는 동안은 작업 표시줄에 보이고, 닫으면 트레이에서 계속 기록. 완전 종료는 트레이 메뉴
- 카드 클릭은 설정 `clickAction`: `paste`(기본)면 팝업을 연 직전 또는 팝업 밖에서 마지막으로 클릭한 창으로 포커스를 돌려 붙여넣고, `copy`면 복사만. Ctrl+C·복사 버튼은 늘 복사만
- 붙여넣을 창은 보통 창만 기억한다 (작업 표시줄·바탕화면·트레이·시작 메뉴 제외). 그 창이 정말 앞으로 왔을 때만 붙여넣고, 아니면 복사만 하고 카드에 "복사되었습니다". 팝업은 숨기지 않는다 (Windows. 다른 OS는 팝업을 닫고 붙여넣음). copymem에서 붙여넣은 항목은 순서를 바꾸지 않는다
- 항상 위에 고정(`alwaysOnTop`, 검색창 오른쪽 압정 버튼): 팝업을 다른 창 위에 띄워 둔다
- `filter`: `all | pinned | image | link`. 목록은 고정 항목이 맨 위, 그다음 최근 사용 순
- 항목 필드 `source: { name, color }`: 복사 순간의 전면 앱 (copymem 자신이면 없음). 검색 대상에 포함. 화면 표시는 설정 `sourceApp`
- 항목 필드 `kind: "link"`, `link: { title, url, domain }`: 주소 하나만 복사했을 때. `title`은 설정 `linkPreview`가 켜져 있을 때만 가져옴
- 설정 값: `{ hotkey(빈 문자열이면 단축키 없음, 트레이로 연다), retention: "7d"|"30d"|"90d"|"forever", toast: "bottom-right"|"top-right"|"bottom-left"|"top-left"|"off", toastSeconds: 2|4|7|10, lastToast, linkPreview, sourceApp, autostart, alwaysOnTop, theme: "light"|"dark", lang: "auto"|"ko"|"en"|"ja", clickAction: "paste"|"copy" }`. 기본값: 보관 30일, 알림 끔, 링크 미리보기 켬, 출처 앱 켬

이벤트: `history-changed`, `popup-shown`, 토스트 창에 `toast`(항목).

## 다음 할 일

`ROADMAP.md` 참고. 권장 순서: 민감정보 보호 → 배포(Microsoft Store, winget).
기기 간 동기화는 나중에 (설계 원칙은 ROADMAP 2단계: 기본 꺼짐, 직접 짝지은 기기만, 기본은 수동 보내기, 민감정보 절대 전송 안 함).

## 저장소 공개 관련

- 라이선스 GPL-3.0-or-later. **코드 기여(PR)는 받지 않는다** (README). 남의 코드를 가져오지 않는다
- 서버 운영 정보(접속 주소, 서버 경로, 프록시 설정)는 저장소에 쓰지 않는다. 로컬 `ops/`(git 제외)에 둔다
- 의존성이 바뀌면 `python scripts/third_party.py`로 THIRD_PARTY_NOTICES.md를 다시 만든다
