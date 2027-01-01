---
version: alpha
name: Refboard
description: Reference and moodboard canvas for Windows and Mac. The images are the colour; the interface is a neutral grey room around them.
colors:
  primary: "#F2B233"
  on-primary: "#1F1A0E"
  primary-bright: "#F7C45A"
  surface: "#323232"
  surface-raised: "#3A3A3A"
  surface-sunken: "#262626"
  board: "#1D1D1D"
  control: "#464646"
  control-hover: "#525252"
  on-surface: "#F2F2F2"
  on-surface-secondary: "#C8C8C8"
  on-surface-muted: "#AEAEAE"
  error: "#FF939D"
  warning: "#FE9257"
  success: "#81EDC6"
  mark-coral: "#EA552F"
  mark-marigold: "#F7B53E"
  mark-marigold-back: "#E0931F"
  mark-coral-on-light: "#D63E1A"
  mark-marigold-on-light: "#E2870C"
  mark-marigold-back-on-light: "#B5641B"
rounded:
  xs: 4px
  sm: 6px
  md: 10px
  lg: 14px
---

# Refboard 3.9.0 design rules

For anyone who changes how Refboard looks, moves or reads. The first half says what Refboard is. The second half bans what makes an interface look generic. **When a banned pattern seems right, use the exception written beside it or ask the owner. Do not invent an exception.**

## Overview

Refboard is a wall for reference images. People use it for hours beside Photoshop or Blender, to compare shapes and judge colour. Three rules follow, and they win over every other rule here:

1. **The user's images are the only loud thing on screen.** If the interface draws the eye before the board does, it is wrong.
2. **Everything has a job.** An element shows state, marks an action or separates two things. If you cannot say which, delete it.
3. **It is an object, not a web page.** Paper peels, notes stick, frames hold things. Borrow from studios, corkboards and light tables. Do not borrow from landing pages and dashboards.

## Colors

The tokens above are the default "Refboard" theme. The source of truth is `native/src/theme.rs`; code reads colours with `th()`, never as literals.

- **Greys are pure neutral in Refboard, Studio, Carbon and Daylight.** No blue, purple or brown tint. A tinted surround changes how the images on it look.
- **Primary is the yellow sticky note from the mark.** It means "live, selected, or the main action". At most one filled primary button per screen. On the board, outlines use `board_accent()`. It is darker on a light board, and lighter when a light theme is on a dark one.
- **Selected means a lighter grey fill and a yellow icon**, never a yellow tint. A tint over grey turns brown.
- **In a switch, the parts not chosen are dimmer:** the text colour mixed into the well, 54% on dark themes and 68% on light ones. Hover lifts them to 80% and 85%. The word stays above 4.5:1.
- **The views in the top bar are the exception, by the owner's choice:** a view not chosen rests at 25% in every theme. Hover and keyboard focus lift it as in other switches.
- **Lines and fills use five strengths:** `HOVER`, `LINE`, `SELECT`, `EDGE` and `STRONG`, through `th().ink()`. `ink()` and `veil()` mix a clean grey; egui's own `from_white_alpha` makes a muddy one. A filled button has no outline. A field does.
- **Words on a colour the user picked are black or white**, whichever reads better: `on_color()`. A dot that offers a colour always has a thin grey edge, so a yellow shows on a light panel and a black on a dark one.
- **Coral belongs to the mark.** It is never a button, a selection or a link.
- **The mark is an R laid out like a board.** The stem is a tall reference, the bowl a pinned one, the leg a note with its corner peeled. Leave a sixth of its width clear around it. Do not outline or tilt it. The wordmark is drawn, not typed.
- **The mark has two sets of colours and no others:** the master for dark surfaces, and a deeper one for light surfaces, where the marigold would fade away. The theme picks the set, never the accent. The pin is paper in both. App icons and installer art always use the master, because nobody knows what they will stand on.
- Mark, wordmark and their colours live in `native/src/brand.rs`. After changing them, rebuild the icon and installer art from `native/` with `cargo test --release brand_assets -- --ignored`.
- **The pictures in `docs/` tell one story: a fox drawn from an old print.** The fox is what a person makes with Refboard. It is not a mascot, so it never appears in the app or as the logo.
- **Error, warning and success** appear only when that is the state. They are never decoration.
- **There are ten themes. A new one replaces an old one.** Each has its own idea and is known from its small card without the name. The first row of the picker is quiet, the second is colour.
- **In a theme the accent carries the character, not the surfaces.** Their tint stays under about 0.05 chroma in OKLCH.
- Dark themes have a light accent with dark words on it. Light themes have a deep accent with white words. Both hold while the pointer is on the button.
- Every theme sets its own error, warning and success, so none of them looks like its accent.
- A theme that goes away hands its id to the nearest one in `by_id()`. Nobody loses their choice.
- Every theme passes the contrast test in `theme.rs`, and every ink, board mark and dialog button the one in `tests.rs` (`every_ink_and_button_can_be_read`). Words need 4.5:1, icons and marks 3:1. Disabled buttons, separators and the views in the top bar are outside it.
- **The board follows the theme** until the user picks a fixed colour for it. A fixed colour never changes by itself. A new whiteboard is white.
- `board` is the lowest layer, darker than `chrome` in every theme, light ones too. Images are judged against it, so its tint is at most half of the chrome's. Refboard, Studio, Carbon and Daylight have none.
- Light boards are light grey, not white, so an image with a white edge does not vanish.
- The inks the app picks by itself turn dark on a light board and light on a dark one, except on an image or another filled item. Medium Gray and Light Gray are closer to the inks, so there the quiet words and lines are stronger: `Tone` in `model.rs`, `INKS` in `ink.rs`. A colour the user picked never changes.
- The split chip means "follows the theme". Nothing else is split.

## Typography

- Interface: Segoe UI. Titles: Segoe UI Semibold through `crate::fonts::strong(size)`. It is the platform's own voice, and this is a Windows tool. On a Mac: Helvetica Neue and its Medium.
- Seven roles, all in `ty::` in `widgets.rs`: `title` 20 and `head` 15 for headings, `body` 13, `small` 12, `label` 13 Semibold for the name of a group, a board or the open document, `value` 12 mono, `key` 11 for keycaps. Nothing else is under 12 px.
- A word never changes weight with its state, because its neighbours would move.
- Board text: `crate::fonts::board(size)`. Never change it; saved boards would reflow.
- Handwriting appears only on lined paper, because that is what the paper is for.
- Monospace is for values whose digits line up or change in place: HEX codes, percentages, pixel sizes, counters, frame rate. Nothing else. Its zero has a slash, so it is never an O. A space goes before "px", none before "%" or "°".
- Sentence case everywhere. What a user typed is shown the way they typed it.

## Hierarchy

- Four levels. Subject: `title`, `head` or `label` in `text`. Action: `body` in `text`. Support: `small` or an icon in `text_sec`. Quiet: `small` or an icon in `text_muted`.
- A heading is never smaller than the words under it. The heading in a menu is the exception: it is `small`, because the names are what people read.
- Quiet is for what is always there: menu keys, window buttons, the actions every selection has. The pointer and keyboard focus lift it.
- On a `SELECT` fill, words use `text`. `text_muted` is too faint there.
- In a panel: 3 px inside a field, 18 between fields, 31 and a hairline between groups. The first group needs no title, because the panel has one.
- The name of a setting is `body`. Its help is `small`, below it.
- Delete is red only under the pointer. At rest it is the last row, alone behind a hairline.
- Add is the only filled button in the top bar. It stays grey, because yellow there would beat the images.

## Layout

Keep the first 80 points of the Mac title bar clear for the native window buttons. Apply the same spacing in the image viewer. Let the filename shorten before the action buttons overlap. Keep the full name available on hover.

Use one Size field for the active drawing tool. The eraser needs no colour controls. Its ring shows the diameter on screen at every board zoom level.

- The board gets the space. Chrome floats, hides or folds away.
- Group with distance first, a hairline second, a box last.
- Put things where the work is: note colours beside the note, not in Settings.
- Use the names, keys and US spelling of Photoshop and Illustrator in the interface ("Brush tool (B)", "Color"). Keys come from `commands.rs` through `tip()` and `keys()`, never typed by hand.
- One left edge per panel. The words of a row, its label and its field start on it; a hover box may reach past it.
- Nothing scrolls sideways. A long name ends in "…", a long row wraps.
- A panel keeps its size and place when its contents change. A scroll bar sits in the margin and pushes nothing.
- A picture and its name read as one: the picture on top, the name below it, no box around both.
- Left-align text and forms. Centre only a single short message on an otherwise empty board.

## Elevation & Depth

A shadow means "this floats above the board" or "this paper is lifted". Fixed panels have none. A lifted note casts a larger shadow than a resting one.

A shadow is three layers, close to wide, through `lift()`. One blur alone ends in a visible line. Its colour is the darkest tone of the theme, and it is softer over a light board.

## Shapes

`xs` for parts inside a control, `sm` for controls, `md` for menus, floating bars and thumbnails, `lg` for dialogs. An outer radius is the inner one plus the space between them. Plain notes and images have almost square corners, because paper and prints do.

## Motion

- Motion answers something the user just did, or shows where something went. Feedback starts on the next frame and never delays the action.
- No particles, dust, sparks or confetti.
- An item nobody touches stays still, and the app goes fully to sleep.
- One moment is allowed to be theatrical: the note peel. Keep everything else quiet around it.
- A panel opens as one thing: first the solid panel, then everything in it together. It closes the other way round. Photographs never show through words.
- A switch moves as one thing. The word and icon light up as the thumb covers them, and only the chosen icon turns yellow. In Subtle the thumb fades in place.
- Every effect respects the Motion setting. Off means nothing moves for show.

## Voice & Content

- Say what happens, using the word on the button: "Delete board", then "Deleted Client A" with Undo.
- An error says what went wrong and what to do next, in plain words, next to the thing that caused it. If the system's own message helps, put it in a tooltip.
- If a label is clear, do not add a sentence that repeats it.
- Sample content is useful or empty. Ask a real question ("Who comes in, and from which side?") instead of filling space.

## Do's and Don'ts

- Do test a change on a board full of photographs, not on an empty one.
- Do check 420 px wide, a light theme, a white board, and Motion off.
- Do name the job of every new element in the commit message.
- Don't add a colour, radius, shadow or font size that has no token.
- Don't copy a pattern because "modern apps have it".

---

# Banned: what makes an interface look generic

## Why it happens

Without a clear direction, people pick the most common answer, so different products come out alike. A default is a decision nobody made.

**A ban list is not enough.** Ban one fashion and the next one takes its place: after purple gradients came cream backgrounds, big serifs and terracotta. So each ban below names what to do instead.

## 1. Colour

| Banned | Do instead |
| --- | --- |
| Indigo, violet or purple-to-blue as the brand or action colour | Primary yellow. Purple only in a theme the user picks by name |
| Gradient fills on text, buttons, panels or backgrounds | One flat token. Gradients only for real light on paper (a fold, a shadow) and a scroll edge |
| Glows, neon edges, blurred colour blobs, "aurora" | A hairline or a shadow |
| Near-black with one acid-green, vermilion or cyan accent | The neutral mid greys above. Carbon is black with white, and no hue |
| Cream background with terracotta, clay or sage | Neutral greys. Paper tones only on things that are paper, and in the theme named Paper, with teal ink |
| Frosted glass panels | Solid surfaces; the user is comparing colours behind them |
| Grey text on a coloured fill; text too faint to read | Text tokens, with the contrast test passing |

## 2. Type

| Banned | Do instead |
| --- | --- |
| Small ALL-CAPS or letter-spaced labels above headings | One heading in sentence case |
| Inter, Roboto or a fashionable serif picked by habit | Segoe UI, for the reason given above |
| Monospace to look technical | Monospace only for changing or aligned values |
| One word of a heading in italics, bold or another colour | A plain heading that says something |
| Title Case For Every Label | Sentence case |

## 3. Layout

| Banned | Do instead |
| --- | --- |
| Cards inside cards; a box around every group | Distance, then a hairline |
| Rows of three identical cards: icon, title, sentence | A list, or show the real thing in miniature |
| Bento grids, big-number stat tiles, decorative sparklines | Nothing. Refboard has no metrics to sell |
| Coloured stripe down the left edge of a card | The selected state from `paint_highlight` |
| Everything centred, everything the same size and spacing | One clear priority per screen |
| A dialog for something that fits in place | Edit in place, and offer Undo |
| Several primary buttons side by side | One primary, the rest plain |

## 4. Decoration

| Banned | Do instead |
| --- | --- |
| Emoji as icons or in labels | `icons.rs`, one stroke weight, and only where it helps. New icons come from Solar Linear, or Vadivam where Solar has none, through `assets/icons.txt`. |
| Sparkles or a magic wand for anything automatic | Draw what it does: Auto-arrange shows a block dropping into place |
| Pulsing or permanent green dots; "Live", "Synced", "Verified" badges | Show a state only when it is unusual or in progress |
| Numbering (01, 02, 03) where order means nothing | Numbers only for real sequences, like storyboard frames |
| Middle dots joining facts ("8 items · today"), arrows on buttons | A comma, or two separate places |
| Floating 3D shapes, generic illustrations, stock avatars | The user's images, or a drawing of the action itself |

## 5. Motion

| Banned | Do instead |
| --- | --- |
| Fade-and-slide-up on everything as it appears | Move only what the user's action moved |
| Bouncing or elastic buttons and icons | A short press and settle |
| Glow or trail that follows the pointer all the time | Nothing. The pointer has no trail |
| Loops on idle elements | Stillness |

## 6. Words

| Banned | Do instead |
| --- | --- |
| Elevate, supercharge, unleash, "unlock your…", empower, seamless, effortless, streamline, transform | The plain verb: add, sort, export |
| "It's not just X, it's Y" | Say what it is |
| Slogans that fit any product | A line that only fits Refboard |
| Neat threes ("calm, honest, crafted") | The one that matters |
| Telling users how it is built ("processed locally", "GPU-powered") | Leave it out unless they must act on it |
| A hint that repeats the button; a disabled button with instructions on it | A better label |
| Exclamation marks, "Oops", greetings | The fact |
| Invented numbers, quotes or customers | Real content or an empty field |
| Em dashes in interface text | A full stop or a comma |

## Before you ship a screen

1. Cover the logo. Could this be another product? Then it is not finished.
2. Point at each element and name its job. Remove one that has none.
3. Read every word aloud as the person using it.
4. Put a full board of photographs behind it. Where does your eye go first?
5. Compare the reasons you gave with what is on screen. Fix whichever is untrue.

`cargo test design_rules` in `native/` catches the parts a program can check: banned words, emoji, middle dots and em dashes in interface text, and purple or tinted defaults in the house theme. The rest needs your eyes.

The file follows the open [DESIGN.md format](https://github.com/google-labs-code/design.md).
