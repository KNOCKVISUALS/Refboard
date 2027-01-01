# Refboard 3.9.0 design and test notes

## The board and the sheet

The board is the main surface. Keep the surrounding controls in one family of neutral greys. Use the darker well to separate groups. Reserve yellow for the current selection. A useful visual target is 60 percent board, 30 percent supporting surfaces and 10 percent emphasis when the inspector is open. The board can use more space when the inspector closes.

The title and its preview share a left edge. The strongest contrast belongs to the artwork. On paper, the white mark and wordmark share one line at the lower right. A dark backing keeps the signature visible on light sheets. The footer stays outside the content area.

## Whiteboard and themes

Select Whiteboard or press 3 to draw on the current board. New whiteboards start with a white background. Select Match theme in Appearance to link a fixed background to the theme. Undo restores the previous color. The first swatch in Properties also links the board to the theme.

## Toolbar

Check the eraser at 2, 16 and 100 px. The size ring must match the area that touches the stroke. Press Tab twice with the pointer at the top of the window. Both toolbars must hide and return together. On a Mac, check the close, minimize and zoom buttons in the board and image viewer.

Use the board name to switch boards, create a board, rename it, or work with files. The menu shows the active board and up to three other boards by last edit. All boards opens the full list. Export image saves one picture. Export A4 pages makes print sheets.

Properties (F7) follows the selection. Clear the selection to see the background, grayscale preview, grid, snapping, layout and spacing. Background and grayscale belong to each board. Grid, snapping and default spacing are shared.

The gear opens Settings. Window contains opacity, Always on top, panel visibility, full screen, click-through and the tray option on Windows. A dot on the gear indicates Always on top. About includes keyboard help and the welcome screen. The magnifying glass opens search. Add includes the eyedropper (I).

For a single image, keep full view, crop, palette extraction, background removal, lock and More on one row. More opens the same menu as a secondary click. For multiple items, More includes alignment and distribution. Expand Position and size in the inspector for precise measurements.

## Search and image controls

The previous search omitted results after 40 entries and searched only the first available text field on items on the current board. Use Ctrl+F or Cmd+F. Type a word. The list checks all boards. Each row is 44 points high. Item results use two lines for the title and board. Visible image results reuse the board texture. Use Up and Down to select, Enter to open and Escape to dismiss. The palette scrolls vertically. A result inside a folded section opens that section.

Image labels are suggestions from the five highest scoring ImageNet classes. Labels are cached for this session. Search does not read text embedded in image pixels. The first search of two or more characters starts local indexing. Exact text and metadata remain available while indexing runs.

Select an unlocked image. A 46-point preview sits beside the file name and source dimensions. Remove background and Extract palette are above the frame and text fields. The original stays available for Undo.

During processing, the selected image and the inspector show a moving line. The progress line indicates activity. It does not estimate a percentage. The status text remains visible with motion off. A 280 ms sweep reveals the new texture once it arrives. Subtle motion uses a fade. Motion off skips the transition.

The local cutout helper uses IS-Net at 768 by 768 pixels. It estimates the foreground fraction from nearby source colours and reduces colour spill. It preserves the original dimensions and multiplies the result by the existing alpha. The helper exits after the cut to release its model and scratch memory. The main app can still load images and save the board during inference.

The app sharpens images below 960 pixels on the longest side. Inspect strands, transparent fabric and low contrast edges before export.

## Motion and accessibility

Menus open in 150 ms and close in 120 ms. The board menu uses the selector as its origin. Search rows enter at 30 ms intervals. Motion off skips the reveal. Moving switches stretch by up to 12 percent. Pressed icons scale to 97 percent. Focus view expands from the selected image.

The default text colours are #F5F5F5 and #C4C4C4 on #383838. Keep new controls reachable through the command palette. Verify visible focus, clipping at narrow widths, high display scale, and motion off. Native screen reader output still needs a device check.

## Export

Ctrl+Shift+E or Cmd+Shift+E opens the A4 dialog. The PDF contains raster pages. PNG and JPG use one file per sheet. Subsequent names end in -002, -003 and so on. The sheet is 2480 by 1754 pixels. The PDF media box is 841.89 by 595.28 points. Overlaps stay together. A large connected cluster can appear small. Folded sections expand for print only. Export image is also in Find anything.

## Memory check

Use the same 150 photos on Windows and macOS. Record the empty board, the loaded board, and the board ten seconds after deletion. Repeat three times without a restart. Compare private bytes on Windows and physical footprint on macOS. Record the GPU separately. Undo retains item metadata and source files. The automated test checks the 150 texture handles and Undo. On a board with at least 64 visible or nearby assets, a small image can use a 128-pixel preview. The 300-image test checks that previews use less than 24 MiB, including mipmaps. Zooming in restores higher resolutions. These tests do not measure memory held by a driver or allocator.


## Verification on Windows

The 3.9.0 Windows build passed 269 offline tests. The live release check and installer argument test run separately. The latter uses a test program to record the arguments. The release helper processed a cat, a portrait and a lemur in 6.55, 2.90 and 2.88 seconds. The time includes starting a separate process and encoding the PNG. Measurements are for these files and this machine only. The cat test reproduced a weak edge near the right ear. Some green spill remains on pale fur against foliage. Check the edge against a contrasting surface before export.

A synthetic test checks a single bright-to-dark transition, a one-pixel strand and an existing partially transparent region. The dense board test uses 300 assets displayed at 54 by 40.5 points. Each preview is 128 by 96 pixels at this scale. The estimated texture allocation with mipmaps is 18.75 MiB. The former 256 by 192 previews used an estimated 75 MiB. These figures exclude the source images, inference and the window system.
