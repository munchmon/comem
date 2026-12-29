<p align="center"><img src="app-icon.png" width="96" alt=""></p>

<h1 align="center">CoMem</h1>

<p align="center">
  가볍고 단순한 Windows 클립보드 기록 관리자<br>
  <b>단축키로 열고, 검색하고, 클릭하면 붙여넣기.</b>
</p>

<p align="center"><a href="README.md">English</a> · <b>한국어</b></p>

<p align="center"><img src="docs/demo/hero-ko.webp" width="800" alt="메시지를 복사하고 Ctrl+Shift+V로 CoMem을 열어 주소를 찾아 클릭으로 붙여넣는 모습"></p>

복사한 글, 이미지, 링크를 쌓아 두었다가 다시 찾아 쓰던 창에 바로 붙여넣는다.
기록은 모두 내 PC에만 저장된다.

## 설치

1. [Releases](../../releases)에서 `CoMem_x.y.z_x64-setup.exe`를 받는다.
2. 실행한다. 관리자 권한은 필요 없다. CoMem은 창을 띄우지 않고 트레이에서 시작한다.
3. 아무거나 복사한 다음 `Ctrl+Shift+V`를 누른다.

64비트 Windows 10과 11에서 동작하고, 한국어·영어·일본어를 지원한다.

> 설치 파일에 아직 코드 서명이 없어서 "Windows의 PC 보호" 창이 뜰 수 있다. 이 페이지에서 받은 파일이라면 **추가 정보 → 실행**을 누른다.

## 할 수 있는 일

### 순서대로 붙여넣기

필요한 순서대로 고르면 `Ctrl+V`를 누를 때마다 다음 항목이 붙는다. 양식을 채울 때 편하다.

<img src="docs/demo/queue-ko.webp" width="800" alt="이름, 전화, 이메일, 주소를 양식에 차례로 붙여넣는 모습">

### 한 번에 붙여넣기

글과 이미지를 함께 골라 `Ctrl+V` 한 번으로 모두 붙여넣는다.

<img src="docs/demo/merge-ko.webp" width="800" alt="글 두 개와 차트 이미지를 문서에 한 번에 붙여넣는 모습">

### 여러 개 고르기

`Ctrl`을 누르고 하나씩, `Shift`를 누르고 한꺼번에 고른다. 고른 항목은 폴더에 파일로 저장할 수도 있다.

<img src="docs/demo/select-ko.webp" width="800" alt="Ctrl과 Shift로 카드를 여러 개 고르는 모습">

### 이미지 편집

화살표를 그리고, 연락처를 모자이크로 가리고, 필요한 만큼 자른다. `Ctrl+C`로 결과를 복사하고 `Esc`로 닫는다. 원본은 기록에 그대로 남는다.

<img src="docs/demo/edit-ko.webp" width="800" alt="이미지에 화살표를 그리고 전화번호를 모자이크한 뒤 복사하는 모습">

### 이미지 속 글자 복사

글자 인식은 인터넷 없이 PC 안에서만 한다. 인식한 글자는 검색으로도 찾을 수 있다. 한국어와 영어를 읽는다.

<img src="docs/demo/ocr-ko.webp" width="800" alt="차트 이미지의 글자를 인식해 붙여넣는 모습">

고정, `#태그`, 복사한 앱 이름으로 검색, 링크 제목, 다크 테마도 있다. 자세한 내용은 [사용 안내서](docs/GUIDE.ko.md)에 있다.

## 단축키

| 할 일 | 방법 |
|---|---|
| CoMem 열기 | `Ctrl+Shift+V` (바꾸거나 없앨 수 있음), 트레이 아이콘 더블클릭 |
| 붙여넣기 | 카드 클릭 |
| 복사만 | `Ctrl+C` |
| 여러 개 선택 | `Space`, `Ctrl`+클릭, `Shift`+클릭 |
| 필터 전환 | `Tab` |
| 태그 | `Ctrl+T` |
| 삭제 | `Ctrl+D` |

## 개인정보

기록은 내 PC의 `%APPDATA%\com.copymem.app`에만 있다. 계정도, 클라우드도, 사용 통계 수집도 없다.

인터넷을 쓰는 때는 셋뿐이다.

| 언제 | 하는 일 | 끄는 방법 |
|---|---|---|
| 웹 주소를 복사했을 때 | 그 페이지에 접속해 제목을 읽는다 | 설정 → 링크 미리보기 |
| 시작할 때와 6시간마다 | 새 버전을 확인해 설치한다 | 설정 → 자동 업데이트 |
| 의견 보내기에서 보내기를 눌렀을 때 | 쓴 글만 익명으로 보낸다 ([자세히](docs/FEEDBACK.md)) | 보내지 않으면 된다 |

> [!IMPORTANT]
> CoMem은 비밀번호를 포함해 복사한 것을 **모두** 기록하고, 기록은 암호화하지 않는다. 비밀번호 관리자를 제외하거나 기록을 잠시 멈추는 기능은 아직 없고, [로드맵](ROADMAP.md)의 다음 순서다. 그때까지 민감한 항목은 `Ctrl+D`로 지운다.

## 직접 빌드하기

Rust, Node.js, Visual Studio C++ 도구가 필요하다. [docs/BUILD.ko.md](docs/BUILD.ko.md)를 본다.

## 기여

버그 제보와 의견은 [Issues](../../issues)에서 환영한다. 혼자 만드는 프로젝트라 **Pull Request는 받지 않는다.**
보안 문제는 [SECURITY.md](SECURITY.md)에 적힌 대로 비공개로 알려 주기 바란다.

## 라이선스

[GPL-3.0-or-later](LICENSE). 함께 배포하는 오픈소스는 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md), 버전별 변경 내용은 [CHANGELOG.md](CHANGELOG.md)에 있다.
