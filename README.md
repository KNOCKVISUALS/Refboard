<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/logo-dark.svg">
    <img src="docs/logo-light.svg" width="305" alt="Refboard">
  </picture>
</h1>

A board for your reference images. Drop them in, arrange them in one click, and keep the window on top while you paint or model.

<a href="https://github.com/KNOCKVISUALS/Refboard/releases/download/v3.7.0/Refboard-Setup-3.7.0.exe"><img src="docs/download-windows.svg" height="52" alt="Download for Windows"></a>&nbsp;
<a href="#install"><img src="docs/download-mac.svg" height="52" alt="Download for Mac"></a>

Version 3.7.0. The Mac version needs macOS 11 or later. [All downloads](https://github.com/KNOCKVISUALS/Refboard/releases/latest)

<br>

<img src="docs/hero.webp" width="830" alt="Refboard with a board of Japanese moon prints laid out like its R logo: a tall print of geese, a round-edged moon, and a yellow note that asks 'Moonlight or lantern?'. One more print is being dragged in.">

## Arrange a pile of images in one click

Drop in as many images as you like, then press <kbd>Ctrl</kbd>+<kbd>P</kbd>. Refboard sizes them into one clean block, for the whole board or only the images you selected.

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/arrange-still.webp">
  <img src="docs/arrange.webp" width="830" alt="Twelve pictures in a loose pile on the left, and the same twelve in one tidy block on the right. A yellow note reads Ctrl+P, Auto-arrange.">
</picture>

## Check your values

Press <kbd>Shift</kbd>+<kbd>G</kbd> to see the whole board in grayscale, or <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>U</kbd> for the selected images. Press it again to bring the colour back.

<img src="docs/values.webp" width="830" alt="One board of prints, in colour on the left and in grayscale on the right. A yellow note reads Shift+G, Value check.">

## Crop without changing the file

Press <kbd>C</kbd>, drag the edges, then press <kbd>Enter</kbd>. The original file stays as it was, so you can change the crop later.

<img src="docs/crop.webp" width="830" alt="A wide print with a tall crop frame around the moon, and the cropped picture beside it. A yellow note reads Shift+C, Crop.">

## Keep it beside your work

- **Always on top** with <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F5</kbd>, over Photoshop, Blender or anything else.
- **Click-through** with <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F8</kbd>. Clicks go to the program below, and the same keys turn it off.
- **Paste from any program** on Windows with <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F6</kbd>. The clipboard lands on your board, even while Refboard is in the tray.
- **Pick a colour anywhere** on the Windows desktop with <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F9</kbd>. A click copies the HEX code.

## Work on the board

- **Flip** with <kbd>Shift</kbd>+<kbd>H</kbd> or <kbd>Shift</kbd>+<kbd>V</kbd>.
- **Write on it** with sticky notes, text, frames, shapes and colour swatches.
- **Look closer.** Double-click an image to compare it with another or take a palette from it.
- **Share a board** as one `.refb` file with <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd>, or as a PNG or JPG with <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>W</kbd>.

Your boards are saved on your computer.

## Shortcuts

The keys and the tool names follow Photoshop and Illustrator.

| Action | Keys |
| --- | --- |
| Find any action | <kbd>Ctrl</kbd>+<kbd>F</kbd> |
| Place images | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd> |
| Auto-arrange | <kbd>Ctrl</kbd>+<kbd>P</kbd> |
| Fit on screen | <kbd>Ctrl</kbd>+<kbd>0</kbd> |
| Pan | <kbd>Space</kbd>+drag |
| Zoom | <kbd>Alt</kbd>+wheel, or <kbd>Z</kbd> |
| Hide the panels | <kbd>Tab</kbd> |
| Brush, eraser | <kbd>B</kbd>, <kbd>E</kbd> |
| Crop | <kbd>C</kbd> |
| Flip horizontal | <kbd>Shift</kbd>+<kbd>H</kbd> |
| Value check | <kbd>Shift</kbd>+<kbd>G</kbd> |
| Eyedropper | <kbd>I</kbd> |
| Note | <kbd>N</kbd> |
| Always on top | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F5</kbd> |

On a Mac, use <kbd>Cmd</kbd> for <kbd>Ctrl</kbd> and <kbd>Option</kbd> for <kbd>Alt</kbd>. [All shortcuts](docs/shortcuts.md)

## Install

**Windows.** Download the [installer](https://github.com/KNOCKVISUALS/Refboard/releases/download/v3.7.0/Refboard-Setup-3.7.0.exe) and open it. If Windows says it protected your PC, choose **More info**, then **Run anyway**.

**Mac.** Open Terminal and paste this line. It works on Apple silicon and Intel.

```
curl -fsSL https://github.com/KNOCKVISUALS/Refboard/releases/latest/download/install-mac.sh | bash
```

You can also download the `.pkg` from [the latest release](https://github.com/KNOCKVISUALS/Refboard/releases/latest). Apple has not checked the app, so macOS blocks it the first time. Open it once, then choose **Open Anyway** in System Settings > Privacy & Security.

Refboard looks for a new version once a day and downloads it, and you choose when to restart. You can turn this off in Settings > Updates.

## Build from source

Refboard is written in Rust. [Building Refboard](docs/building.md) covers the build, the installers and releases, and [DESIGN.md](DESIGN.md) holds the design rules.

## Credits

The prints and objects in the pictures are public domain works from The Metropolitan Museum of Art. The icons are from Solar and Vadivam. [Full credits](docs/credits.md)
