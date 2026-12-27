# OpenFree design spec

What the app looks like today, element by element. Write what you want in the **Your change** column, in plain words, then hand this file back and it gets built. An empty cell means keep it.

Everything here was captured from the running app at 150% scaling. Sizes are in logical pixels, so they are 1.5 times larger in the pictures.

## What must not change

- The pill never takes focus or blocks the cursor. Otherwise the paste lands in the wrong place.
- Light, dark and system themes all have to work.
- Every action has a visible button. Nothing appears only on hover.
- Icons in the app come from [Lucide](https://lucide.dev/icons). Any Lucide icon can be used, and so can your own SVG.

## 1. App icon

| Element | Now | Your change |
| --- | --- | --- |
| Large, 32 px and up | [`assets/icon.svg`](../assets/icon.svg): white text cursor, four dark sound bars, orange tile | |
| Small, 16 to 24 px | [`assets/icon-small.svg`](../assets/icon-small.svg): same idea with two bars, on whole pixels | |
| Colors | Tile `#F26430`, cursor `#FFFFFF`, bars `#2A1710` | |
| Tile corner | 15 on a 64 grid | |

<img src="../assets/icon.svg" width="128"> <img src="../assets/icon.svg" width="48"> <img src="../assets/icon-small.svg" width="24"> <img src="../assets/icon-small.svg" width="16">

**Known problems:** the cursor reads as a dog bone. A speech bubble with a cursor inside was also tried, and it reads as a butt.

**To replace it:** a square SVG, plus a simpler version for 16 px. It has to be recognizable at 16 px on both a light and a dark taskbar, because the tray is where it is seen most.

## 2. The pill

![Every pill state, dark and light](screens/pill-states.png)

| Element | Now | Your change |
| --- | --- | --- |
| Position | Bottom center of the main screen, 72 above the bottom edge | |
| Shape | 36 tall, fully round, 16 side padding, 8 between icon and text, at most 380 wide | |
| Surface | `popover` fill, 1 px `border` outline, no shadow | |
| Text | 14 px, regular | |
| Motion | Appears and disappears at once. Only the bars and the spinner move | |

| State | Icon | Text | Stays for | Your change |
| --- | --- | --- | --- | --- |
| Listening | 12 bars that follow your voice, each 2 wide and up to 16 tall | Listening | while you talk | |
| Writing | Spinner | Writing | until done | |
| Pasted | Check, `success` | Pasted | 0.9 s | |
| Copied | Copy | Copied, press Ctrl+V | 3.5 s | |
| Nothing heard | Mic, `muted` | Nothing heard | 1.6 s | |
| Problem | Circle alert, `danger` | What went wrong | 5 s | |

## 3. The window

![Dictations, dark](screens/window-dark.png)
![Dictations, light](screens/window-light.png)

| Element | Now | Your change |
| --- | --- | --- |
| Size | Opens at 940 × 620, no smaller than 720 × 460 | |
| Title bar | 34 tall, same color as the page, no outline, no app name | |
| Tabs | Segmented control in the title bar: Dictations, Settings. Known problem: the "g" in Settings is slightly cut off | |
| Left column | 288 wide, 1 px divider | |
| Search | Small field, search icon, clear button | |
| List row | One line of text at 14 px, date below at 12 px, star when pinned | |
| Selected row | `list active` fill, no outline | |
| Detail line | Date, word count, cleanup level, in `muted` | |
| Pin, Delete | Small ghost buttons. Pin has a star, Delete has no icon | |
| Editor | Fills the space, 1 px outline, gray ring when focused | |
| Cleanup levels | Small outline buttons: Raw, Light, Clean, Polished, then your prompts. The current one is filled | |
| Undo cleanup | Small ghost button, dimmed when there is nothing to undo | |
| Copy | Small button, copy icon | |

Other states:

| State | Picture | Your change |
| --- | --- | --- |
| No dictations yet | [window-empty-dark.png](screens/window-empty-dark.png) | |
| Searching | [window-search-dark.png](screens/window-search-dark.png) | |
| Cleaning up: spinner in the button, other model levels dimmed | [window-cleaning-dark.png](screens/window-cleaning-dark.png) | |
| Confirming a delete | [window-delete-dark.png](screens/window-delete-dark.png) | |

## 4. Settings

![Settings, top](screens/settings-top-dark.png)
![Settings, bottom](screens/settings-bottom-dark.png)

Light versions: [top](screens/settings-top-light.png), [bottom](screens/settings-bottom-light.png).

| Element | Now | Your change |
| --- | --- | --- |
| Layout | One scrolling column, at most 640 wide, on the left | |
| Sections | Shortcuts, Text, App. 32 apart, headings semibold | |
| Shortcuts | Two columns. Each is a button; press it, then the new keys | |
| Corrections, cleanup prompts | Text boxes of 5 and 4 lines, with help below | |
| Theme, days kept | Radio buttons in a row | |
| Start with Windows | Switch | |

## 5. Colors

These are the stock neutral colors of GPUI Kit. Change them here and they change everywhere.

| Name | Used for | Dark | Light | Your change |
| --- | --- | --- | --- | --- |
| `background` | Window | `#0A0A0A` | `#FFFFFF` | |
| `foreground` | Text, voice bars | `#FAFAFA` | `#0A0A0A` | |
| `muted` | Dates, help text | `#A3A3A3` | `#737373` | |
| `border` | Lines and outlines | `#262626` | `#E5E5E5` | |
| `popover` | Pill, dialogs | `#0A0A0A` | `#FFFFFF` | |
| `list active` | Selected row | `#1E40AF` at 20% | `#BFDBFE` at 20% | |
| `tab bar` | Behind the tabs | `#171717` | `#F5F5F5` | |
| `tab active` | Current tab | `#0A0A0A` | `#FFFFFF` | |
| `selection` | Selected text | `#1D4ED8` at 30% | `#55A0FC` at 30% | |
| `ring` | Keyboard focus | `#737373` | `#A3A3A3` | |
| `success` | Pasted | `#4ADE80` | `#22C55E` | |
| `danger` | Problems, delete | `#F87171` | `#EF4444` | |

The orange in the icon appears nowhere else in the app yet.

## 6. Type and shape

| Element | Now | Your change |
| --- | --- | --- |
| Font | The Windows system font, Segoe UI | |
| Sizes | 18 empty state, 16 headings and editor, 14 most text, 12 dates | |
| Corners | 6 for controls, 8 for dialogs, fully round for the pill | |
| Spacing | Steps of 4: 4, 8, 12, 16, 24, 32 | |

## 7. Anything else

| Where | Your change |
| --- | --- |
| | |
| | |
| | |

## For whoever builds it

Pill: `src/overlay.rs`. Window: `src/workspace.rs`. Settings: `src/settings.rs`. Colors come from the GPUI Kit theme, so change them with a theme file, not in the views. Read the gpui-kit skills first. After changing an icon SVG, rebuild `assets/icon.ico` with the small drawing at 16, 20 and 24 px and the large one at 32, 40, 48, 64, 128 and 256.
