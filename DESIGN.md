---
version: alpha
name: Refboard
description: Reference and moodboard canvas for Windows and Mac. The images are the colour; the interface is a neutral grey room around them.
colors:
  primary: "#F2B233"
  on-primary: "#1F1A0E"
  primary-bright: "#F7C45A"
  surface: "#383838"
  surface-raised: "#404040"
  surface-sunken: "#2A2A2A"
  control: "#484848"
  control-hover: "#565656"
  on-surface: "#F5F5F5"
  on-surface-secondary: "#C4C4C4"
  on-surface-muted: "#A3A3A3"
  error: "#FF8585"
  warning: "#FF9F5A"
  success: "#7CCB9A"
  mark-coral: "#EA552F"
  mark-marigold: "#F7B53E"
  mark-marigold-back: "#E0931F"
rounded:
  sm: 7px
  md: 10px
  lg: 14px
---

# Refboard design rules

For anyone who changes how Refboard looks, moves or reads. The first half says what Refboard is. The second half bans what makes an interface look generic. **When a banned pattern seems right, use the exception written beside it or ask the owner. Do not invent an exception.**

## Overview

Refboard is a wall for reference images. People use it for hours beside Photoshop or Blender, to compare shapes and judge colour. Three rules follow, and they win over every other rule here:

1. **The user's images are the only loud thing on screen.** If the interface draws the eye before the board does, it is wrong.
2. **Everything has a job.** An element shows state, marks an action or separates two things. If you cannot say which, delete it.
3. **It is an object, not a web page.** Paper peels, notes stick, frames hold things. Borrow from studios, corkboards and light tables. Do not borrow from landing pages and dashboards.

## Colors

The tokens above are the default "Refboard" theme. The source of truth is `native/src/theme.rs`; code reads colours with `th()`, never as literals.

- **Greys are pure neutral.** No blue, purple or brown tint. A tinted surround changes how the images on it look.
- **Primary is the yellow sticky note from the mark.** It means "live, selected, or the main action". At most one filled primary button per screen. On light boards, outlines use `board_accent()`, which is darker.
- **Coral belongs to the mark.** It is never a button, a selection or a link.
- **The mark is an R laid out like a board.** The stem is a tall reference, the bowl a pinned one, the leg a note with its corner peeled. Leave a sixth of its width clear around it. Do not recolour, outline or tilt it. The wordmark is drawn, not typed.
- Mark, wordmark and their colours live in `native/src/brand.rs`. After changing them, rebuild the icon and installer art from `native/` with `cargo test --release brand_assets -- --ignored`.
- **The pictures in `docs/` borrow the mark's layout, not the mark.** Tall piece, round piece, yellow note: source, result, key to press. Never use one as the logo or icon.
- **Error, warning and success** appear only when that is the state. They are never decoration.
- The other themes are choices the user makes. Each needs its own idea, and passes the contrast test in `theme.rs`.

## Typography

- Interface: Segoe UI. Titles: Segoe UI Semibold through `crate::fonts::strong(size)`. It is the platform's own voice, and this is a Windows tool. On a Mac: Helvetica Neue and its Medium.
- Board text: `crate::fonts::board(size)`. Never change it; saved boards would reflow.
- Handwriting appears only on lined paper, because that is what the paper is for.
- Monospace is for values whose digits line up or change in place: HEX codes, frame rate. Nothing else.
- Sentence case everywhere. What a user typed is shown the way they typed it.

## Layout

- The board gets the space. Chrome floats, hides or folds away.
- Group with distance first, a hairline second, a box last.
- Put things where the work is: note colours beside the note, not in Settings.
- Use the names, keys and US spelling of Photoshop and Illustrator in the interface ("Brush tool (B)", "Color"). Keys come from `commands.rs` through `tip()` and `keys()`, never typed by hand.
- Left-align text and forms. Centre only a single short message on an otherwise empty board.

## Elevation & Depth

A shadow means "this floats above the board" or "this paper is lifted". Fixed panels have none. A lifted note casts a larger shadow than a resting one.

## Shapes

`sm` for controls, `md` for menus and thumbnails, `lg` for floating bars and dialogs. A radius inside another is smaller than the outer one. Plain notes and images have almost square corners, because paper and prints do.

## Motion

- Motion answers something the user just did, or shows where something went. Feedback starts on the next frame and never delays the action.
- No particles, dust, sparks or confetti.
- An item nobody touches stays still, and the app goes fully to sleep.
- One moment is allowed to be theatrical: the note peel. Keep everything else quiet around it.
- Every effect respects the Motion setting. Off means nothing moves for show.

## Voice & Content

- Say what happens, using the word on the button: "Delete board", then "Deleted Client A" with Undo.
- An error says what went wrong and what to do next.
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
| Gradient fills on text, buttons, panels or backgrounds | One flat token. Gradients only for real light on paper: a fold, a shadow |
| Glows, neon edges, blurred colour blobs, "aurora" | A hairline or a shadow |
| Near-black with one acid-green, vermilion or cyan accent | The neutral mid greys above |
| Cream background with terracotta, clay or sage | Neutral greys. Paper tones only on things that are paper |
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
