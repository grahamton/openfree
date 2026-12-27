# OpenFree design spec

What the app looks like today, element by element. Write what you want different in the **Your change** column. An empty cell means keep it.

The pictures come from the running app at 150% scaling. Sizes are in logical pixels, so they are 1.5 times larger in the pictures.

## What must not change

- The pill never takes focus or blocks the cursor. Otherwise the paste lands in the wrong place.
- Light, dark and system themes all have to work.
- Every action has a visible button. Nothing appears only on hover.
- Icons in the app come from [Lucide](https://lucide.dev/icons). Any Lucide icon can be used, and so can your own SVG.

## The direction

- **Achromatic Void** (dark) and **Achromatic Paper** (light): no color at all, except red on the button that deletes for good.
- **Silence Aperture**, the icon: a white ring around a dark opening.
- **Stippled Terrain**, the pill: ridges drawn from your voice, with dots of grain under them.
- Soft round shapes, thin outlines, and the strongest contrast on whatever is chosen.

## 1. App icon

| Element | Now | Your change |
| --- | --- | --- |
| Large, 40 px and up | [`assets/icon.svg`](../assets/icon.svg): white ring on a dark tile, with 3×3 grain around it | |
| Small, 16 to 32 px | [`assets/icon-small.svg`](../assets/icon-small.svg): a bolder ring and no grain, so it stays clear | |
| Colors | Tile `#050506` (small `#0A0A0C`), ring and grain `#FFFFFF`, outline `#8A8A94` | |
| Tile corner | 14 on a 64 grid | |

<img src="../assets/icon.svg" width="128"> <img src="../assets/icon.svg" width="48"> <img src="../assets/icon-small.svg" width="24"> <img src="../assets/icon-small.svg" width="16">

## 2. The pill

![Every pill state, dark and light](screens/pill-states.png)

| Element | Now | Your change |
| --- | --- | --- |
| Position | Bottom center of the main screen, 72 above the bottom edge | |
| Shape | Capsule, 44 tall and 336 wide, or 372 for a problem | |
| Surface | `background` fill, 1 px `strong border`, no shadow | |
| Text | 12 px, medium | |
| Motion | Appears and disappears at once. The ridges move while it listens and writes. Nothing moves when "Animation effects" is off in Windows, but the ridges still follow your voice | |

| State | Icon | Text | Stays for | Drawing | Your change |
| --- | --- | --- | --- | --- | --- |
| Listening | | | while you talk | Seven ridges that rise with your voice, brighter toward the front, with 2×2 dots under them | |
| Writing | | Writing | until done | The same ridges as slow, even waves | |
| Pasted | Check | Pasted | 0.9 s | One flat line | |
| Copied | Copy | Copied, press Ctrl+V | 3.5 s | A line along the top and the bottom, with dots inside | |
| Nothing heard | Mic, `muted` | Nothing heard | 1.6 s | A faint line near the bottom | |
| Problem | Circle alert | What went wrong | 5 s | A square wave along the top | |

## 3. The window

![Dictations, dark](screens/window-dark.png)
![Dictations, light](screens/window-light.png)

| Element | Now | Your change |
| --- | --- | --- |
| Size | Opens at 940 × 620, no smaller than 720 × 460 | |
| Title bar | 44 tall, same color as the page, 1 px line below. Icon at 20 px and the name at 14 px on the left | |
| Tabs | Capsule in the middle of the title bar: Dictations, Settings. The current one is inverted | |
| Left column | 268 wide, with a line of 2 px dots after it | |
| Search | Capsule, 36 tall, search icon, clear button | |
| List | Grouped by day: Today, Yesterday, then the date | |
| List row | One line of text at 12 px, then time and cleanup level in `muted`, and a star when pinned | |
| Selected row | `selected row` fill and outline, semibold. Under the pointer, other rows get a fainter fill and no outline | |
| Detail line | Date, word count, cleanup level, in `muted`, level with the text | |
| Pin, Delete | Small round buttons with a thin outline. Pin has a star | |
| Editor | No outline. Text at 17 px with wide lines, in a column 580 wide | |
| Cleanup levels | In a dock 16 above the bottom edge: Raw, Light, Clean, Polished, then your prompts. The current one is inverted. In a narrow window they wrap, and Undo and Copy stay in the corner | |
| Undo | In the dock, after a thin line, dimmed when there is nothing to undo | |
| Copy | In the dock, inverted, copy icon | |

Other states:

| State | Picture | Your change |
| --- | --- | --- |
| No dictations yet: icon at 56 px, a strip of moving ridges, and the hotkey to hold | [window-empty-dark.png](screens/window-empty-dark.png) | |
| Searching. With no result, it says "No matches found" | [window-search-dark.png](screens/window-search-dark.png) | |
| Cleaning up: the button says "Cleaning…", a strip of waves floats above the dock, other model levels are dimmed | [window-cleaning-dark.png](screens/window-cleaning-dark.png) | |
| Confirming a delete | [window-delete-dark.png](screens/window-delete-dark.png) | |

## 4. Settings

![Settings, dark](screens/settings-dark.png)
![Settings, light](screens/settings-light.png)

| Element | Now | Your change |
| --- | --- | --- |
| Layout | Four cards, two by two, at most 780 wide and 16 apart. One column in a narrow window | |
| Cards | `surface` fill, 1 px outline, 20 inside, headings 14 px semibold | |
| Shortcuts | Name on the left, keys on the right in monospace. Press the keys to change them: they turn inverted and say "Press new keys, or Esc" | |
| Corrections, cleanup prompts | Text boxes of 5 lines in monospace, with help below. A prompt line that is not used gets a warning under the help | |
| Theme, days kept | Capsules. The chosen one is inverted | |
| Start with Windows | Switch, white or black when on | |
| Warnings (keys in use, files missing) | Circle alert and plain text, no red | |

## 5. Colors

All text is at least 4.5:1 against what it sits on, and outlines that carry meaning at least 3:1. The values are in [`assets/theme.json`](../assets/theme.json).

| Name | Used for | Dark | Light | Your change |
| --- | --- | --- | --- | --- |
| `background` | Window, pill, text boxes | `#050506` | `#FAFAFA` | |
| `surface` | Cards, search, tabs, dock, dialogs | `#0D0D0F` | `#FFFFFF` | |
| `foreground` | Text | `#F4F4F5` | `#111113` | |
| `strong` | Chosen and main buttons, ridges, selected title | `#FFFFFF` | `#000000` | |
| `muted` | Dates, help, buttons that are not chosen | `#9A9AA0` | `#5C5C62` | |
| `border` | Cards, search, thin lines | White at 12% | Black at 12% | |
| `strong border` | Pill, dock, shortcut keys, dotted line | White at 28% | Black at 24% | |
| `hover` | Row or button under the pointer | `#16161A` | `#EFEFF1` | |
| `selected row` | Fill, then outline | `#222227`, `#62626C` | `#E4E4E8`, `#86868F` | |
| `selection` | Selected text | White at 22% | Black at 18% | |
| `ring` | Keyboard focus | `#8E8E98` | `#52525B` | |
| `danger` | Deleting for good, and the window's close button under the pointer | `#F87171` | `#DC2626` | |

## 6. Type and shape

| Element | Now | Your change |
| --- | --- | --- |
| Font | The Windows system font, Segoe UI. Monospace for shortcut keys and the text boxes in Settings | |
| Sizes | 18 empty state, 17 editor, 14 headings and name, 12 everything else | |
| Corners | 8 for keys, 12 for rows and text boxes, 16 for cards and dialogs, 22 for the dock, fully round for the rest | |
| Spacing | Steps of 4: 4, 8, 12, 16, 20, 24 | |

## 7. Anything else

| Where | Your change |
| --- | --- |
| | |
