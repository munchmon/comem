# Building CoMem

**English** · [한국어](BUILD.ko.md)

CoMem is a [Tauri 2](https://v2.tauri.app) app: Rust in `src-tauri/`, plain HTML, CSS and JavaScript in `src/`. There is no front-end build step.

## You need

- 64-bit Windows 10 or 11 with WebView2 (already part of Windows 11)
- [Rust](https://rustup.rs) (stable, MSVC toolchain)
- [Node.js](https://nodejs.org) 18 or later
- Visual Studio or Build Tools with **Desktop development with C++**

## Set up once

```powershell
npm install
```

```powershell
powershell -ExecutionPolicy Bypass -File scripts\redist.ps1
```

The second command copies four Visual C++ runtime DLLs from Visual Studio to `src-tauri\redist`. The first build also downloads ONNX Runtime, so you need an internet connection.

## Run

```powershell
npx tauri dev --config src-tauri/local.conf.json
```

`local.conf.json` gives your build its own name (`CoMem Local`) and data folder (`%APPDATA%\com.copymem.local`), so it doesn't touch the history of an installed CoMem. Quit the installed CoMem first, because both use the same shortcut.

## Build an installer

```powershell
npx tauri build --bundles nsis --config src-tauri/local.conf.json
```

The installer appears in `src-tauri\target\release\bundle\nsis`.

> [!WARNING]
> Keep `--config src-tauri/local.conf.json`. Without it, the build fails at the end because it needs the official update signing key, and the app it produces **updates itself to the official version**, replacing your changes. Builds made with this file have no update server, so **Check for updates** shows an error.

To publish your own version with updates, create your own signing key and change the update address, as described in [UPDATE.md](UPDATE.md) (Korean). Also change `FEEDBACK_URL` in `src-tauri/src/lib.rs`; otherwise feedback from your users goes to the CoMem author.

## Work on the interface only

```powershell
python -m http.server 8000 --directory src
```

Open `http://localhost:8000`. Outside Tauri, `mock.js` stands in for the back end with sample data. `toast.html?demo=queue` and `editor.html?id=3` show the other windows.

## Check text recognition

From `src-tauri`, with the path of a PNG that contains text:

```powershell
$env:COPYMEM_OCR_SAMPLE = 'C:\path\to\image.png'; cargo test ocr -- --ignored --nocapture
```

This prints the results of the built-in recognizer and of Windows side by side.

## Record the demos

The animations in the README are recorded from the real app with sample data. You need Python with Pillow, `ffmpeg` and Microsoft Edge.

```powershell
npx tauri build --debug --no-bundle --config scripts/demo/demo.conf.json
```

```powershell
python -X utf8 scripts/demo/record.py en docs/demo hero queue merge select edit ocr
```

Recording takes over the screen and mouse, and stops if you move the mouse or another window appears. Use `ko` for the Korean versions.
