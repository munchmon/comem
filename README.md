<p align="center"><img src="app-icon.png" width="96" alt=""></p>

<h1 align="center">CoMem</h1>

<p align="center">
  A lightweight clipboard history for Windows.<br>
  <b>Open it with a hotkey, search, click to paste.</b>
</p>

<p align="center"><b>English</b> · <a href="README.ko.md">한국어</a></p>

<p align="center"><img src="docs/demo/hero-en.webp" width="800" alt="Copy a message, open CoMem with Ctrl+Shift+V, search for an address and click it to paste"></p>

CoMem keeps the text, images and links you copy, so you can find them again and paste them where you were typing.
Everything is stored on your PC.

## Install

1. Download `CoMem_x.y.z_x64-setup.exe` from [Releases](../../releases).
2. Run it. No administrator rights needed. CoMem starts in the system tray, without opening a window.
3. Copy something, then press `Ctrl+Shift+V`.

Works on 64-bit Windows 10 and 11, in English, Korean and Japanese. The setup wizard itself is in Korean.

> The installer is not code-signed yet, so Windows may show "Windows protected your PC". Choose **More info → Run anyway** if you downloaded it from this page.

## What it does

### Paste in order

Pick items in the order you need. Each `Ctrl+V` pastes the next one, which makes filling in forms quick.

<img src="docs/demo/queue-en.webp" width="800" alt="Name, phone, email and address pasted one after another into a form">

### Paste everything at once

Pick text and images together, then paste them all with a single `Ctrl+V`.

<img src="docs/demo/merge-en.webp" width="800" alt="Two pieces of text and a chart pasted into a document in one go">

### Select several items

Hold `Ctrl` to add one at a time, or `Shift` to take a whole range. You can also save the selection to a folder as files.

<img src="docs/demo/select-en.webp" width="800" alt="Selecting cards with Ctrl and Shift">

### Edit images

Draw arrows, pixelate private details or crop. `Ctrl+C` copies the result, `Esc` closes the editor, and the original stays in your history.

<img src="docs/demo/edit-en.webp" width="800" alt="Adding an arrow and pixelating a phone number, then copying the image">

### Copy text out of images

Text recognition runs offline on your PC. Recognized text can also be found with search. It reads Korean and English.

<img src="docs/demo/ocr-en.webp" width="800" alt="Recognizing the text in a chart and pasting it">

There are also pins, `#tags`, search by source app, link titles and a dark theme. See the [user guide](docs/GUIDE.md).

## Shortcuts

| Do this | With |
|---|---|
| Open CoMem | `Ctrl+Shift+V` (you can change or remove it), or double-click the tray icon |
| Paste | Click a card |
| Copy without pasting | `Ctrl+C` |
| Select several | `Space`, `Ctrl`+click, `Shift`+click |
| Switch filter | `Tab` |
| Tag | `Ctrl+T` |
| Delete | `Ctrl+D` |

## Privacy

Your history stays in `%APPDATA%\com.copymem.app` on your PC. There is no account, no cloud and no analytics.

CoMem connects to the internet for three things only:

| When | What happens | Turn it off |
|---|---|---|
| You copy a web address | CoMem opens that page to read its title | Settings → Link preview |
| At startup and every 6 hours | It checks for a new version and installs it | Settings → Auto update |
| You press Send in Send feedback | Only the text you typed is sent, anonymously ([details, in Korean](docs/FEEDBACK.md)) | Don't send any |

> [!IMPORTANT]
> CoMem records **everything** you copy, including passwords, and the history is not encrypted. It cannot yet skip password managers or pause recording; that is [next on the roadmap](ROADMAP.md). Until then, delete sensitive items with `Ctrl+D`.

## Build it yourself

You need Rust, Node.js and the Visual Studio C++ tools. See [docs/BUILD.md](docs/BUILD.md).

## Contributing

Bug reports and ideas are welcome in [Issues](../../issues). This is a one-person project, so **pull requests are not accepted**.
Please report security problems privately, as described in [SECURITY.md](SECURITY.md).

## License

[GPL-3.0-or-later](LICENSE). Bundled open-source components are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Version history: [CHANGELOG.md](CHANGELOG.md).
