<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/logo-dark.svg">
    <img src="docs/logo-light.svg" width="240" alt="Refboard">
  </picture>
</h1>

**To draw a fox, you look at pictures of foxes. Refboard puts them in one window and keeps it in front while you draw.**

<a href="https://github.com/KNOCKVISUALS/Refboard/releases/download/v3.9.0/Refboard-Setup-3.9.0.exe"><img src="docs/download-windows.svg" height="52" alt="Download for Windows"></a>&nbsp;
<a href="https://github.com/KNOCKVISUALS/Refboard/releases/download/v3.9.0/Refboard-Mac-3.9.0.dmg"><img src="docs/download-mac.svg" height="52" alt="Download for Mac"></a>

Free for Windows and Mac. The Mac version needs macOS 11 or later.

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/hero-still.webp">
  <img src="docs/hero.webp" width="830" alt="Pictures of foxes, a moon and a robe lie over an empty drawing. They move into the Refboard window and form a tidy block. Beside it, a red fox under the moon gets drawn.">
</picture>

On the left, a drawing in any art program. On the right, Refboard.

It works the same for a game character, a tattoo, a costume, a 3D model or a room you want to paint. Artists call these pictures references, and a board full of them a reference board or moodboard.

## Put in every picture you find

Drag picture files in, or copy a picture in your browser and paste it. On Windows, you can also drag a picture straight from Pinterest or another page. Then press **Auto-arrange**, and the pile becomes one tidy block.

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/arrange-still.webp">
  <img src="docs/arrange.webp" width="830" alt="Twelve loose pictures move into one tidy block.">
</picture>

<kbd>Ctrl</kbd>+<kbd>V</kbd> pastes, <kbd>Ctrl</kbd>+<kbd>P</kbd> arranges.

## Keep it in front of your work

Press <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F5</kbd>, and Refboard stays in front of Photoshop, Blender or any other program. You can also select **Settings → Window → Always on top**.

To draw on what is below, press <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F8</kbd>. Your clicks then pass through Refboard. Press the same keys to stop.

## Crop to the part you need

There are foxes in this print, under the tree. Crop to them and the rest is out of your way. The picture file does not change, so you can move the crop later.

<img src="docs/find.webp" width="830" alt="A dark print of a tree with tiny foxes at its roots, and a large crop that shows the foxes.">

Select a picture, then press <kbd>C</kbd>.

## Look at light and colour

<img src="docs/light.webp" width="385" alt="A drawing of a fox, half in colour and half in grey."> <img src="docs/colour.webp" width="385" alt="A magnifier over an orange flame in a print, with the colour code below it.">

**Light and dark.** Turn the colour off and see if the fox still stands out from the night. Press <kbd>Shift</kbd>+<kbd>G</kbd> for the whole board, or select one picture and press <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>U</kbd>.

**Colour.** Press <kbd>I</kbd>, point at a picture and click to copy its colour. On Windows, <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F9</kbd> does this anywhere on the screen.

## Draw to explain

Press <kbd>3</kbd> for the whiteboard. Draw with the brush or the highlighter, on an empty board or on top of your pictures.

Press <kbd>B</kbd> for the brush or <kbd>E</kbd> for the eraser. Drag **Size** or use <kbd>[</kbd> and <kbd>]</kbd> to change the eraser diameter from 2 to 100 px. Touch a stroke to erase it. Press <kbd>Tab</kbd> to hide or show both toolbars.

## What are you drawing?

<img src="docs/finish.webp" width="830" alt="The finished drawing: a red fox looks at the moon. A small print beside it shows a fox in the same pose.">

The fox sits like the one in the old print. The moon came from another print.

<a href="https://github.com/KNOCKVISUALS/Refboard/releases/download/v3.9.0/Refboard-Setup-3.9.0.exe"><img src="docs/download-windows.svg" height="52" alt="Download for Windows"></a>&nbsp;
<a href="https://github.com/KNOCKVISUALS/Refboard/releases/download/v3.9.0/Refboard-Mac-3.9.0.dmg"><img src="docs/download-mac.svg" height="52" alt="Download for Mac"></a>

<details>
<summary>More that Refboard can do</summary>

- Flip a picture to see it with fresh eyes: <kbd>Shift</kbd>+<kbd>H</kbd> or <kbd>Shift</kbd>+<kbd>V</kbd>.
- Add notes, text, frames, shapes and colour swatches.
- Double-click a picture to see it large, compare it with another or take a palette from it.
- On Windows, copy a picture in any program and press <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F6</kbd> to put it on your board.
- Select an image and click **Remove background** beside **Extract palette**. Undo restores the original.
- Press **Ctrl+F** to search all boards. Refboard checks text and file names first. It also identifies common subjects in images on your computer.
- Press **Ctrl+Shift+E** to export landscape A4 pages as PDF, PNG or JPG. You can also share an editable `.refb` file.
- Choose one of ten themes. For a board with a fixed background, select **Settings → Appearance → Match theme**.
- Your boards are saved on your computer.

</details>

[All shortcuts](docs/shortcuts.md). On a Mac, use <kbd>Cmd</kbd> for <kbd>Ctrl</kbd> and <kbd>Option</kbd> for <kbd>Alt</kbd>.

## Install

Version 3.9.0. [All downloads](https://github.com/KNOCKVISUALS/Refboard/releases/latest)

**Windows.** Download the [installer](https://github.com/KNOCKVISUALS/Refboard/releases/download/v3.9.0/Refboard-Setup-3.9.0.exe) and open it. If Windows says it protected your PC, choose **More info**, then **Run anyway**.

**Mac.** Download the [Mac disk image](https://github.com/KNOCKVISUALS/Refboard/releases/download/v3.9.0/Refboard-Mac-3.9.0.dmg). Open the DMG and drag **Refboard** to **Applications**. Eject the disk image, then open **Refboard** from Applications. The same download works on Apple silicon and Intel Macs.

Refboard looks for a new version once a day and downloads it, and you choose when to restart. You can turn this off in Settings > Updates.

## Build from source

Refboard is written in Rust. [Building Refboard](docs/building.md) covers the build, the installers and releases, and [DESIGN.md](DESIGN.md) holds the design rules.

## Credits

The old prints and objects in the pictures are public domain works from The Metropolitan Museum of Art. The icons are from Solar and Vadivam. [Full credits](docs/credits.md)
