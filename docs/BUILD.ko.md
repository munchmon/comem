# CoMem 직접 빌드하기

[English](BUILD.md) · **한국어**

CoMem은 [Tauri 2](https://v2.tauri.app) 앱이다. `src-tauri/`는 Rust, `src/`는 순수 HTML·CSS·JavaScript이고 프론트엔드 빌드 과정은 없다.

## 준비물

- WebView2가 있는 64비트 Windows 10 또는 11 (Windows 11에는 들어 있음)
- [Rust](https://rustup.rs) (stable, MSVC)
- [Node.js](https://nodejs.org) 18 이상
- **C++를 사용한 데스크톱 개발**을 설치한 Visual Studio 또는 Build Tools

## 처음 한 번

```powershell
npm install
```

```powershell
powershell -ExecutionPolicy Bypass -File scripts\redist.ps1
```

두 번째 명령은 Visual Studio에서 Visual C++ 런타임 DLL 4개를 `src-tauri\redist`로 복사한다. 첫 빌드 때 ONNX Runtime을 내려받으므로 인터넷이 필요하다.

## 실행

```powershell
npx tauri dev --config src-tauri/local.conf.json
```

`local.conf.json`은 직접 만든 앱에 다른 이름(`CoMem Local`)과 데이터 폴더(`%APPDATA%\com.copymem.local`)를 준다. 그래서 설치해 쓰던 CoMem의 기록을 건드리지 않는다. 둘이 같은 단축키를 쓰니 설치한 CoMem은 먼저 종료한다.

## 설치 파일 만들기

```powershell
npx tauri build --bundles nsis --config src-tauri/local.conf.json
```

설치 파일은 `src-tauri\target\release\bundle\nsis`에 생긴다.

> [!WARNING]
> `--config src-tauri/local.conf.json`을 빼지 않는다. 빼면 공식 업데이트 서명 키가 필요해서 빌드가 마지막에 실패하고, 만들어진 앱은 **공식 버전으로 자동 업데이트되어** 고친 내용이 사라진다. 이 파일로 만든 앱에는 업데이트 서버가 없어서 **업데이트 확인**을 누르면 오류가 나온다.

자기 버전을 업데이트까지 붙여 배포하려면 [UPDATE.md](UPDATE.md)대로 자기 서명 키를 만들고 업데이트 주소를 바꾼다. `src-tauri/src/lib.rs`의 `FEEDBACK_URL`도 바꿔야 한다. 그대로 두면 사용자의 의견이 CoMem 제작자에게 간다.

## 화면만 고칠 때

```powershell
python -m http.server 8000 --directory src
```

`http://localhost:8000`을 연다. Tauri 밖에서는 `mock.js`가 가짜 데이터로 백엔드를 대신한다. 다른 창은 `toast.html?demo=queue`, `editor.html?id=3`으로 본다.

## 글자 인식 확인

`src-tauri` 폴더에서 글자가 든 PNG 경로를 넣어 실행한다.

```powershell
$env:COPYMEM_OCR_SAMPLE = 'C:\path\to\image.png'; cargo test ocr -- --ignored --nocapture
```

내장 인식기와 Windows 글자 인식의 결과가 나란히 나온다.

## 데모 다시 찍기

README의 움직이는 화면은 가짜 데이터를 넣은 실제 앱을 녹화한 것이다. Python과 Pillow, `ffmpeg`, Microsoft Edge가 필요하다.

```powershell
npx tauri build --debug --no-bundle --config scripts/demo/demo.conf.json
```

```powershell
python -X utf8 scripts/demo/record.py ko docs/demo hero queue merge select edit ocr
```

찍는 동안 화면과 마우스를 쓴다. 마우스를 움직이거나 다른 창이 뜨면 멈춘다. 영어판은 `en`으로 찍는다.
