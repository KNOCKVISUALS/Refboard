## New in Refboard 3.9.0

- Select the eraser with **E**. Drag **Size**, type a value from 2 to 100 px, or press **[** and **]**. Fast drags now check the full path.
- Press **Tab** to hide or show the top bar and left toolbar together.
- Select **Remove background** beside **Extract palette**. Image processing runs on your computer.
- Use **Find anything** to search boards, text, filenames and image subjects.
- Export landscape A4 pages as PDF, PNG or JPG. Refboard keeps overlapping items together and adds a watermark to each page.
- On Mac, the board and image viewer leave space for the native close, minimize and zoom buttons.

## Fixes

- Auto-save writes the last edit even when you stop using the board.
- Deleting a board cancels its pending imports. Imports on other boards continue.
- The viewer copies fewer image details when you browse a large board.
- The board follows the selected theme unless you set a fixed background colour.

Boards with drawings need version 3.8.0 or later.

## Install on a Mac
Paste this in Terminal:

```
curl -fsSL https://github.com/KNOCKVISUALS/Refboard/releases/latest/download/install-mac.sh | bash
```

You can also use the .pkg. Apple has not checked the app, so macOS blocks it the first time. Open it once, then choose Open Anyway in System Settings > Privacy & Security.
