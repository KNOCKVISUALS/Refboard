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
rounded:
  sm: 7px
  md: 10px
  lg: 14px
---

# Refboard design rules

For anyone, person or AI agent, who changes how Refboard looks, moves or reads. The first half says what Refboard is. The second half bans what makes an interface look machine-made. **When a banned pattern seems right, use the exception written beside it or ask the owner. Do not invent an exception.**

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

# Banned: what makes an interface look AI-made

## Why it happens

A model that is given no direction picks the most common answer, so different products come out alike. In one benchmark of 120 generated interfaces from five tools, looks and layouts converged across tools, and over 25% of the design reasons the tools gave were not in what they built [1]. Another paper warns that making generation effortless makes the sameness worse [2].

**A ban list is not enough.** Once "no purple gradients" became a common instruction, models moved together to the next default: cream backgrounds, big serifs and terracotta [3][4]. So each ban below names what to do instead, and the list includes the second wave.

None of this proves that something was made by AI. People use these patterns too. They are banned because they are defaults, and a default is a decision nobody made. Most sources are working designers' checklists, not studies.

## 1. Colour

| Banned | Do instead |
| --- | --- |
| Indigo, violet or purple-to-blue as the brand or action colour [3][5][6] | Primary yellow. Purple only in a theme the user picks by name |
| Gradient fills on text, buttons, panels or backgrounds [4][5][6] | One flat token. Gradients only for real light on paper: a fold, a shadow |
| Glows, neon edges, blurred colour blobs, "aurora" [4][6] | A hairline or a shadow |
| Near-black with one acid-green, vermilion or cyan accent [6][7] | The neutral mid greys above |
| Cream background with terracotta, clay or sage [3][4][7] | Neutral greys. Paper tones only on things that are paper |
| Frosted glass panels [5][6] | Solid surfaces; the user is comparing colours behind them |
| Grey text on a coloured fill; text too faint to read [5][6] | Text tokens, with the contrast test passing |

## 2. Type

| Banned | Do instead |
| --- | --- |
| Small ALL-CAPS or letter-spaced labels above headings [4][5][7] | One heading in sentence case |
| Inter, Roboto or a fashionable serif picked by habit [5][6] | Segoe UI, for the reason given above |
| Monospace to look technical [4][6][7] | Monospace only for changing or aligned values |
| One word of a heading in italics, bold or another colour [5][7] | A plain heading that says something |
| Title Case For Every Label [5] | Sentence case |

## 3. Layout

| Banned | Do instead |
| --- | --- |
| Cards inside cards; a box around every group [4][5][6] | Distance, then a hairline |
| Rows of three identical cards: icon, title, sentence [5][6] | A list, or show the real thing in miniature |
| Bento grids, big-number stat tiles, decorative sparklines [5][6] | Nothing. Refboard has no metrics to sell |
| Coloured stripe down the left edge of a card [5][6][8] | The selected state from `paint_highlight` |
| Everything centred, everything the same size and spacing [5][6] | One clear priority per screen |
| A dialog for something that fits in place [6] | Edit in place, and offer Undo |
| Several primary buttons side by side [6] | One primary, the rest plain |

## 4. Decoration

| Banned | Do instead |
| --- | --- |
| Emoji as icons or in labels [4][5][8] | `icons.rs`, one stroke weight, and only where it helps. New icons come from Solar Linear, or Vadivam where Solar has none, through `assets/icons.txt`. |
| Sparkles or a magic wand for anything automatic [5] | Draw what it does: Auto-arrange shows a block dropping into place |
| Pulsing or permanent green dots; "Live", "Synced", "Verified" badges [4][5] | Show a state only when it is unusual or in progress |
| Numbering (01, 02, 03) where order means nothing [5][7] | Numbers only for real sequences, like storyboard frames |
| Middle dots joining facts ("8 items · today"), arrows on buttons [5][7] | A comma, or two separate places |
| Floating 3D shapes, generic illustrations, stock avatars [5] | The user's images, or a drawing of the action itself |

## 5. Motion

| Banned | Do instead |
| --- | --- |
| Fade-and-slide-up on everything as it appears [5][7] | Move only what the user's action moved |
| Bouncing or elastic buttons and icons [5][6] | A short press and settle |
| Glow or trail that follows the pointer all the time [5] | Nothing. The pointer has no trail |
| Loops on idle elements [4][5] | Stillness |

## 6. Words

| Banned | Do instead |
| --- | --- |
| Elevate, supercharge, unleash, "unlock your…", empower, seamless, effortless, streamline, transform [4] | The plain verb: add, sort, export |
| "It's not just X, it's Y" [4][5] | Say what it is |
| Slogans that fit any product [4][5] | A line that only fits Refboard |
| Neat threes ("calm, honest, crafted") | The one that matters |
| Telling users how it is built ("processed locally", "GPU-powered") [4] | Leave it out unless they must act on it |
| A hint that repeats the button; a disabled button with instructions on it [4] | A better label |
| Exclamation marks, "Oops", greetings | The fact |
| Invented numbers, quotes or customers [5] | Real content or an empty field |
| Em dashes in interface text [5][7] | A full stop or a comma |

## Before you ship a screen

1. Cover the logo. Could this be another product? Then it is not finished.
2. Point at each element and name its job. Remove one that has none.
3. Read every word aloud as the person using it.
4. Put a full board of photographs behind it. Where does your eye go first?
5. Compare the reasons you gave with what is on screen. Fix whichever is untrue.

`cargo test design_rules` in `native/` catches the parts a program can check: banned words, emoji, middle dots and em dashes in interface text, and purple or tinted defaults in the house theme. The rest needs your eyes.

## Sources

Read on 24 December 2026.

1. Imteyaz et al., [Design Theater: Evaluating the Gap Between User-Facing Design Reasoning and Implementation in Generative UI Tools](https://arxiv.org/abs/2607.22928) (abstract).
2. Shin et al., [Interrogating Design Homogenization in Web Vibe Coding](https://arxiv.org/abs/2603.13036) (abstract; an analysis, not an experiment).
3. Superlinear Academy, [How to Stop AI from Designing Obviously AI-Generated UIs](https://yage.ai/share/llm-ui-smells-two-step-audit-en-20261212.html) (labelled by its publisher as AI-generated).
4. Taylor Finley, [LLM UI Smells & How to Avoid Them](https://gist.github.com/birep/bb865b2799d3f86d55fde62d7911afbb) (the author says it was mostly compiled by AI from their own correction notes).
5. Andrija Prelec, [60+ Signs of AI Slop in UI Design](https://supercharge.design/blog/60-signs-of-ai-slop-in-ui-design).
6. Pixelslop, [AI Slop Pattern Catalog](https://cdn.jsdelivr.net/npm/pixelslop@0.3.8/dist/skill/resources/ai-slop-patterns.md).
7. Anthropic, [frontend-design guidance](https://github.com/anthropics/skills/tree/main/skills/frontend-design), which lists the looks its own models fall back on.
8. Refero, [Anti-AI-Slop Guide](https://github.com/referodesign/refero_skill).

Rows without a number are Refboard's own rules. The file follows the open [DESIGN.md format](https://github.com/google-labs-code/design.md).
