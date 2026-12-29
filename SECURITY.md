# Security / 보안

[English](#english) · [한국어](#한국어)

## English

### Report a problem

Please don't open a public issue. On this repository's **Security** tab, choose **Report a vulnerability**. Only the maintainer can see the report.

Say which version you use, how to reproduce the problem and what an attacker could do. Never include real passwords or clipboard contents.

CoMem is maintained by one person, so a reply may take some days. Fixes are released for the latest version only.

### What to know

- CoMem records everything you copy, including passwords. Skipping password managers and pausing are [not available yet](ROADMAP.md).
- The history in `%APPDATA%\com.copymem.app` is **not encrypted**. Programs running under your Windows account can read it.
- Updates are signed, and CoMem installs only updates whose signature matches the key built into the app.
- The installer has no Windows code signature yet. Download it only from the official Releases page.

## 한국어

### 문제 알리기

공개 이슈로 올리지 말고, 이 저장소의 **Security** 탭에서 **Report a vulnerability**를 눌러 알려 주기 바란다. 관리자만 볼 수 있다.

쓰는 버전, 재현하는 방법, 공격자가 할 수 있는 일을 적는다. 실제 비밀번호나 클립보드 내용은 넣지 않는다.

혼자 관리하는 프로젝트라 답이 며칠 걸릴 수 있다. 수정은 최신 버전에만 한다.

### 알아 둘 것

- CoMem은 비밀번호를 포함해 복사한 것을 모두 기록한다. 비밀번호 관리자 제외와 기록 일시정지는 [아직 없다](ROADMAP.md).
- `%APPDATA%\com.copymem.app`의 기록은 **암호화하지 않는다**. 내 Windows 계정으로 실행한 프로그램은 읽을 수 있다.
- 업데이트는 서명되어 있고, 앱에 들어 있는 키와 서명이 맞을 때만 설치한다.
- 설치 파일에는 아직 Windows 코드 서명이 없다. 공식 Releases에서만 받는다.
