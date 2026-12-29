# CoMem user guide

**English** · [한국어](GUIDE.ko.md)

- [Opening and closing](#opening-and-closing)
- [Finding things](#finding-things)
- [Pasting](#pasting)
- [Working with several items](#working-with-several-items)
- [Pins and tags](#pins-and-tags)
- [Images](#images)
- [Settings](#settings)
- [Questions](#questions)

## Opening and closing

Press `Ctrl+Shift+V`, or double-click the CoMem icon in the system tray.

The window stays open until you close it with **X**, so you can paste several things in a row. After closing it, CoMem keeps recording in the background. To stop it completely, right-click the tray icon and choose **Quit**.

The pin button next to the search box keeps CoMem above other windows.

## Finding things

Start typing to search. Search looks through:

- the text you copied and link titles
- tags (`#work` finds only that tag)
- the name of the app you copied from, such as `chrome`
- text recognized in images

`Tab` switches between **All**, **Pinned**, **Images** and **Links**. `↑` and `↓` move between cards. `Esc` clears the selection first, then the search.

Copying the same thing again moves the existing card to the top instead of adding another one.

## Pasting

Click a card to paste it into the window you were using. If CoMem isn't sure which window that is, it only copies the item, and you press `Ctrl+V` yourself.

To always copy without pasting, set **When you click a card** to **Copy only**. `Ctrl+C` always just copies the highlighted card.

## Working with several items

| Select | How |
|---|---|
| One more item | `Ctrl`+click, the ⊕ button, or `Space` for the highlighted card (with an empty search box) |
| A range | Click ⊕ on the first card, then `Shift`+click the last one |

Selected cards show a number: the order in which they will be pasted. The bar at the bottom then offers:

- **Paste one by one:** each `Ctrl+V` pastes the next item. A small window shows what comes next, and **Stop** ends it early. Until it ends, `Ctrl+V` pastes from this list in every app.
- **Paste all at once:** joins the items and puts them on the clipboard. Press `Ctrl+V` where you want them. Text can be joined with a new line, comma, space or tab. If images are included, the target app must accept formatted content; plain text fields receive only the text.
- **Save:** writes each item to a folder you choose, text as `.txt` and images as `.png`.
- **Delete selected:** deletes right away, without asking.

![Pasting items one by one](demo/queue-en.webp)

## Pins and tags

- **Pinned** items stay at the top and are never removed automatically.
- Press `Ctrl+T` to add tags, then search for `#tag`. Tags alone don't protect an item from being removed.

## Images

Image cards have extra buttons for editing, text recognition and saving as a file.

### Editor

| Tool | Key | Tool | Key |
|---|---|---|---|
| Pen | `P` | Ellipse | `O` |
| Highlighter | `H` | Text | `T` |
| Arrow | `A` | Pixelate | `M` |
| Rectangle | `R` | Crop | `C` |

| Do this | With |
|---|---|
| Copy the result and keep editing | `Ctrl+C` |
| Copy and close | `Ctrl+S` |
| Save as a file | `Ctrl+Shift+S` |
| Undo, redo | `Ctrl+Z`, `Ctrl+Y` |
| Close | `Esc` |

A copied result becomes a new item; the original image doesn't change. **`Esc` closes the editor without asking, so copy or save first.**

### Text recognition

Press the recognize button on an image card, open the recognized text and choose **Copy text**. It works offline and reads Korean and English. If the built-in recognizer fails, CoMem uses the one in Windows. Check the result: similar-looking characters are sometimes misread.

## Settings

| Setting | Default | Notes |
|---|---|---|
| Open shortcut | `Ctrl+Shift+V` | Click it and press a new combination. `Backspace` or `Delete` removes it; you can then open CoMem from the tray |
| When you click a card | Paste right away | |
| Keep history for | 30 days | 7, 30 or 90 days, or forever |
| Copy notification | Off | Appears briefly after each copy; you can add tags in it |
| Color | Blue | Blue or dark |
| Language | Auto | Korean, English or Japanese |
| Show source app | On | |
| Link preview | On | Opens each web address you copy to read its title |
| Launch at startup | Off | |
| Auto update | On | |

**Clear history** deletes everything except pinned items.

Whatever period you choose, CoMem keeps at most 20,000 texts and links and 1,000 images, plus your pinned items. Text larger than 5 MB isn't recorded.

## Questions

**Does CoMem record my passwords?**
Yes, if you copy them, and the history isn't encrypted. Delete them with `Ctrl+D`. Skipping password managers and pausing are [planned](../ROADMAP.md). Until then you can quit CoMem from the tray before copying something sensitive.

**Windows warned me about the installer.**
The installer isn't code-signed yet. If you downloaded it from the official Releases page, choose **More info → Run anyway**.

**The shortcut does nothing.**
Look for the CoMem icon in the system tray (it may be behind the **^** arrow). If it isn't there, start CoMem from the Start menu; it starts in the tray without opening a window. If it is there, another app may be using the same combination: double-click the icon and set a different shortcut in Settings.

**It copied but didn't paste.**
Click inside the window you want to paste into, then click the card again. If it still only copies, press `Ctrl+V`.

**Where is my data, and how do I remove it?**
In `%APPDATA%\com.copymem.app`. When uninstalling, tick the box to delete app data; otherwise the history stays on your PC.

**Is there a Mac, Linux or phone version?**
No. Only Windows is supported.
