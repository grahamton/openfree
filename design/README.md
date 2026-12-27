# OpenFree design spec

What the app looks like today, element by element, alongside the locked-in reimagined design in the **Your change** column. An empty cell means keep it.

Everything in the **Now** column was captured from the running app at 150% scaling. Sizes are in logical pixels, so they are 1.5 times larger in the pictures.

## What must not change

- The pill never takes focus or blocks the cursor. Otherwise the paste lands in the wrong place.
- Light, dark and system themes all have to work.
- Every action has a visible button. Nothing appears only on hover.
- Icons in the app come from [Lucide](https://lucide.dev/icons). Any Lucide icon can be used, and so can your own SVG.

## Locked design direction

- **Polarity:** **Achromatic Void** (dark) and **Achromatic Paper** (light) — 0% chroma with soft multi-step tonal elevation (`canvas` → `surface` → `surfaceHover`), zero blue/orange accents.
- **App icon:** **Silence Aperture** — circular void carved cleanly from deterministic monochrome grain on a `#050506` tile with a subtle translucent hairline so it separates cleanly on both light and dark taskbars.
- **Dictation pill:** **Stippled Terrain** — `Capsule` (`rounded-full`), `2 px` stipple grain tucked beneath 7 occluded `PathBuilder` horizon ridges.
- **Window & Settings:** Soft rounded geometry, quiet `2 px` vertical stipple rules, centered borderless editor with a solid-surface floating `Capsule` cleanup dock, and balanced 2×2 tonal Settings cards.

## 1. App icon

| Element | Now | Your change |
| --- | --- | --- |
| Large, 32 px and up | [`assets/icon.svg`](../assets/icon.svg): white text cursor, four dark sound bars, orange tile | **Silence Aperture** ([`assets/icon.svg`](../assets/icon.svg)): deterministic `2.4×2.4` stochastic grain (`#FFFFFF` at 100% and 46% opacity) filling the tile, carved cleanly by a centered `r=14.5` `#050506` circular void ringed in `#FFFFFF` (`2.2` stroke). Rebuild `assets/icon.ico` from the new SVGs. |
| Small, 16 to 24 px | [`assets/icon-small.svg`](../assets/icon-small.svg): same idea with two bars, on whole pixels | **Silence Aperture (small)** ([`assets/icon-small.svg`](../assets/icon-small.svg)): pixel-snapped `2×2` perimeter grain (`#FFFFFF` at 88% opacity) framing a crisp `r=3.6` carved ring (`1.6` stroke). |
| Colors | Tile `#F26430`, cursor `#FFFFFF`, bars `#2A1710` | Tile `#050506`, grain & ring `#FFFFFF`, outer hairline `#808080` at `34%` opacity (no orange). |
| Tile corner | 15 on a 64 grid | `14` on a 64 grid (`3.5` on the 16 grid), with `1.5` (`1` at 16 px) hairline border inset half-stroke so the tile stays crisp on both dark and light taskbars. |

<img src="../assets/icon.svg" width="128"> <img src="../assets/icon.svg" width="48"> <img src="../assets/icon-small.svg" width="24"> <img src="../assets/icon-small.svg" width="16">

**Resolved from previous pass:** replaced the dog-bone cursor and orange tile with a pure achromatic negative-noise aperture recognizable at 16 px on both light and dark Windows 11 trays.

## 2. The pill

![Every pill state, dark and light](screens/pill-states.png)

| Element | Now | Your change |
| --- | --- | --- |
| Position | Bottom center of the main screen, 72 above the bottom edge | Keep. |
| Shape | 36 tall, fully round, 16 side padding, 8 between icon and text, at most 380 wide | **Capsule** (`rounded-full`), `44 px` tall, `336 px` standard width (`372–380 px` max for long problem text), zero outer padding (canvas fills edge-to-edge inside clip). |
| Surface | `popover` fill, 1 px `border` outline, no shadow | `canvas` fill (`#050506` Void / `#FAFAFA` Paper), `1 px` `borderStrong` outline, soft drop shadow (`0 14px 36px rgba(0,0,0,0.58)` dark / `0 10px 28px rgba(0,0,0,0.10)` light). |
| Text | 14 px, regular | `12 px` medium system sans (`Segoe UI`), centered when shown, zero text during `Listening`. |
| Motion | Appears and disappears at once. Only the bars and the spinner move | Smooth 60 fps while visible (`window.request_animation_frame()` or `16 ms` timer only while the pill window is open). Stop repainting immediately when hidden. |

| State | Icon | Text | Stays for | Your change |
| --- | --- | --- | --- | --- |
| Listening | 12 bars that follow your voice, each 2 wide and up to 16 tall | Listening | while you talk | **Stippled Terrain:** 7 occluded `PathBuilder` horizon ridges filled with `canvas` and stroked with `fgStrong` (`1.5 px` front, `1.0 px` back, `42%→100%` alpha), carrying a live `2×2` stipple-grain shadow band tucked beneath each crest. No label needed. |
| Writing | Spinner | Writing | until done | Turbulence flattens into synchronized laminar travelling sine waves with a subtle `canvas` knockout plaque holding centered `Writing`. |
| Pasted | Check, `success` | Pasted | 0.9 s | All 7 ridges collapse to a single razor-flat horizon line with centered `Pasted` (no green icon). |
| Copied | Copy | Copied, press Ctrl+V | 3.5 s | Twin horizontal rails (`9 px` from top/bottom) with subtle `2×2` stipple ticks framing centered `Copied, press Ctrl+V`. |
| Nothing heard | Mic, `muted` | Nothing heard | 1.6 s | Quiet muted bottom horizon with gentle thermal micro-tremor and centered `Nothing heard` in `muted`. |
| Problem | Circle alert, `danger` | What went wrong | 5 s | Clipped square-wave fault-line ridge along the top edge (`fgStrong`) with centered problem text (no red icon). |

## 3. The window

![Dictations, dark](screens/window-dark.png)
![Dictations, light](screens/window-light.png)

| Element | Now | Your change |
| --- | --- | --- |
| Size | Opens at 940 × 620, no smaller than 720 × 460 | Keep (`rounded-2xl` outer corners when framed, soft shadow). |
| Title bar | 34 tall, same color as the page, no outline, no app name | `44 px` tall on `canvas`, whisper `1 px` bottom `border`; left side holds `20×20` **Silence Aperture** SVG + `OpenFree` (`14 px` medium). |
| Tabs | Segmented control in the title bar: Dictations, Settings. Known problem: the "g" in Settings is slightly cut off | Centered **Capsule** (`rounded-full`) segmented control on `surface` with `1 px` `border`; active tab inverted (`fgStrong` fill, `canvas` text). Generous horizontal padding (`16 px` each side) so "Settings" never clips. |
| Left column | 288 wide, 1 px divider | `268 px` wide, separated from the editor by a **2 px vertical stipple rule** (`2×2` dots every `6 px`, inset `16 px` top/bottom). |
| Search | Small field, search icon, clear button | `36 px` tall **Capsule** (`rounded-full`) input on `surface` with `1 px` `border`, Lucide search icon, visible `×` clear button when non-empty. |
| List row | One line of text at 14 px, date below at 12 px, star when pinned | Date-grouped (`Today`, `Yesterday`, `Dec 20`) with subtle `dim` group headings; `rounded-xl` (`12 px`) rows, 1-line truncated preview (`12 px` medium), time · cleanup level below (`12 px` `dim`), right-aligned Lucide star when pinned. |
| Selected row | `list active` fill, no outline | Soft `surfaceHover` fill (`#16161A` Void / `#EFEFF1` Paper) + **3 px vertical `2 px`-stipple bar** along its left edge (no blue). |
| Detail line | Date, word count, cleanup level, in `muted` | Keep on the left of a quiet top row inside the writing room (`Today, 8:04 PM · 16 words · Raw`). |
| Pin, Delete | Small ghost buttons. Pin has a star, Delete has no icon | Visible `rounded-full` outlined buttons on the right of the detail line (`Pin` with Lucide star icon; `Delete` outlined in `border`). No hover-only actions. |
| Editor | Fills the space, 1 px outline, gray ring when focused | Borderless centered reading sheet (`max-w 580 px`), `17 px` (`1.68` line-height) directly on `canvas`, generous breathing room (`24–32 px` sides, bottom clearance for floating dock). |
| Cleanup levels | Small outline buttons: Raw, Light, Clean, Polished, then your prompts. The current one is filled | Inside a **floating Capsule cleanup dock** centered `16 px` above the bottom edge (solid `surface` fill, `1 px` `borderStrong`, soft shadow — no CSS backdrop-blur required). Active level inverted (`fgStrong` fill, `canvas` text). |
| Undo cleanup | Small ghost button, dimmed when there is nothing to undo | Visible `Undo` button with icon inside the Capsule dock, separated from cleanup levels by a subtle `1 px` vertical divider; dimmed when disabled. |
| Copy | Small button, copy icon | Solid inverted `Copy` **Capsule** button (`fgStrong` fill, `canvas` text, Lucide copy icon) anchored on the right end of the Capsule dock. |

Other states:

| State | Picture | Your change |
| --- | --- | --- |
| No dictations yet | [window-empty-dark.png](screens/window-empty-dark.png) | Centered serene stack: `56×56` **Silence Aperture** SVG, live calm `180×26` **Stippled Terrain** capsule preview, `18 px` headline `Hold [Ctrl+Shift+Space] and talk` (shortcut rendered as a soft `rounded-lg` keycap), quiet `12 px` subtitle. |
| Searching | [window-search-dark.png](screens/window-search-dark.png) | Live-filtered date-grouped rows inside the `268 px` column with visible `×` clear button in the Capsule search field; muted `No matches found` when empty. |
| Cleaning up: spinner in the button, other model levels dimmed | [window-cleaning-dark.png](screens/window-cleaning-dark.png) | Active button shows `Cleaning…` while other model buttons dim; a sleek `190×26` laminar **Stippled Terrain** Capsule (`5` ridges, `2 px` stipple) floats immediately above the cleanup dock until finished. |
| Confirming a delete | [window-delete-dark.png](screens/window-delete-dark.png) | Inline confirmation replacing the `Pin` / `Delete` controls in place: `Delete?` prompt + solid inverted `Delete` pill + subtle outlined `Cancel` pill (avoids heavy modal interruption while keeping confirmation explicit). |

## 4. Settings

![Settings, top](screens/settings-top-dark.png)
![Settings, bottom](screens/settings-bottom-dark.png)

Light versions: [top](screens/settings-top-light.png), [bottom](screens/settings-bottom-light.png).

| Element | Now | Your change |
| --- | --- | --- |
| Layout | One scrolling column, at most 640 wide, on the left | Centered balanced **2×2 grid** (`max-w 780 px`, `16 px` gap, collapses to 1 column when narrow) of soft `rounded-2xl` tonal cards (`surface` fill, `1 px` `border`, `20 px` padding). |
| Sections | Shortcuts, Text, App. 32 apart, headings semibold | Four distinct cards: **Shortcuts**, **App**, **Corrections**, and **Your cleanup prompts** (`14 px` semibold headings). |
| Shortcuts | Two columns. Each is a button; press it, then the new keys | Four stacked label + keycap rows inside the Shortcuts card; buttons use `rounded-lg` monospace keycaps on `canvas` with `borderStrong`, inverting (`fgStrong`/`canvas`) with `Press keys…` while recording. |
| Corrections, cleanup prompts | Text boxes of 5 and 4 lines, with help below | Dedicated cards with `rounded-xl` `5`-line monospace `Textarea` fields on `canvas` fill (`1 px` `border`), `12 px` `dim` help text below. |
| Theme, days kept | Radio buttons in a row | Smooth **Capsule** (`rounded-full`) segmented pickers on `canvas` with `1 px` `border`; active choice inverted (`fgStrong`/`canvas`). |
| Start with Windows | Switch | Smooth achromatic **Capsule** toggle switch (`fgStrong` track / `canvas` thumb when on, `canvas` track / `muted` thumb when off). |

## 5. Colors

**Achromatic Void (Dark)** and **Achromatic Paper (Light)** — 0% chroma soft tonal stepping replacing stock neutral/blue GPUI Kit defaults. Change them with a custom GPUI Kit theme JSON so they apply everywhere.

| Name | Used for | Dark | Light | Your change |
| --- | --- | --- | --- | --- |
| `background` (`canvas`) | Window, pill, editor desk, Settings inputs | `#0A0A0A` | `#FFFFFF` | `#050506` (Void) / `#FAFAFA` (Paper) |
| `surface` | Cards, search pill, tab shell, floating dock | — | — | `#0D0D0F` (Void) / `#FFFFFF` (Paper) |
| `foreground` | Body text, editor prose | `#FAFAFA` | `#0A0A0A` | `#F4F4F5` (Void) / `#111113` (Paper) |
| `fgStrong` | Focal inverted buttons, icon ring, terrain crests | — | — | `#FFFFFF` (Void) / `#000000` (Paper) |
| `muted` | Dates, metadata, secondary buttons | `#A3A3A3` | `#737373` | `#8E8E93` (Void) / `#636369` (Paper) |
| `dim` | Group headers, help text, timestamps | — | — | `#5A5A60` (Void) / `#8E8E95` (Paper) |
| `border` | Whisper hairlines, card/input edges | `#262626` | `#E5E5E5` | `rgba(255,255,255,0.09)` / `rgba(0,0,0,0.09)` |
| `borderStrong` | Floating dock, pill, keycaps, pinned pill | — | — | `rgba(255,255,255,0.18)` / `rgba(0,0,0,0.18)` |
| `popover` | Pill, dialogs | `#0A0A0A` | `#FFFFFF` | Use `canvas` for pill, `surface` for docks/overlays. |
| `list active` (`surfaceHover`) | Selected row, active ghost pill | `#1E40AF` at 20% | `#BFDBFE` at 20% | `#16161A` (Void) / `#EFEFF1` (Paper) + 3 px stipple bar (zero blue). |
| `tab bar` | Behind the tabs | `#171717` | `#F5F5F5` | `surface` with `1 px` `border`. |
| `tab active` | Current tab | `#0A0A0A` | `#FFFFFF` | Inverted: `fgStrong` fill, `canvas` text. |
| `selection` | Selected text | `#1D4ED8` at 30% | `#55A0FC` at 30% | `rgba(255,255,255,0.18)` (Void) / `rgba(0,0,0,0.14)` (Paper) (zero blue). |
| `ring` | Keyboard focus | `#737373` | `#A3A3A3` | `rgba(255,255,255,0.30)` (Void) / `rgba(0,0,0,0.28)` (Paper). |
| `success` | Pasted | `#4ADE80` | `#22C55E` | Pure polarity/horizon state (`fgStrong` on `canvas`) — no green. |
| `danger` | Problems, delete | `#F87171` | `#EF4444` | Pure polarity/fault-ridge state (`fgStrong` on `canvas`) — no red. |

## 6. Type and shape

| Element | Now | Your change |
| --- | --- | --- |
| Font | The Windows system font, Segoe UI | Keep `Segoe UI` (system sans) for UI & editor prose; use monospace for keyboard shortcuts, Corrections/Prompts textareas, and tabular numeric readouts. |
| Sizes | 18 empty state, 16 headings and editor, 14 most text, 12 dates | `18 px` empty-state headline, `17 px` editor (`1.68` line-height), `14 px` card headings & brand, `12–13 px` controls, rows, and metadata. |
| Corners | 6 for controls, 8 for dialogs, fully round for the pill | Smooth ladder: `16 px` (`rounded-2xl`) cards & window frame, `12 px` (`rounded-xl`) rows & textareas, `8 px` (`rounded-lg`) keycaps, **Capsule** (`rounded-full`) for pill, tabs, search, cleanup dock, and action pills. |
| Spacing | Steps of 4: 4, 8, 12, 16, 24, 32 | Keep 4 px grid; use surgical `2 px` vertical stipple rules and the `3 px` active-row stipple bar instead of harsh heavy dividers. |

## 7. Anything else

| Where | Your change |
| --- | --- |
| Full-window noise | Intentionally skipped repeating background-image noise in GPUI; surgical `2 px` stipple rules and live `canvas()` terrain strips keep reading calm and rendering cheap. |
| Floating dock surface | Solid `surface` fill + `borderStrong` + shadow (no CSS `backdrop-filter: blur`), so it maps 1:1 to GPUI. |
| Title bar clipping | Extra horizontal padding on Capsule tabs fixes the slightly clipped "g" in `Settings`. |

## For whoever builds it

- **Pill (`src/overlay.rs`):** Replace the 12 bar `div`s with a GPUI `canvas()` element clipped by `.rounded_full().overflow_hidden()` inside the existing transparent `WS_EX_NOACTIVATE` popup window. Each frame paints 7 occluded `PathBuilder::fill()` (`canvas`) + `PathBuilder::stroke()` (`fgStrong`) polygons and ~120 `2×2` `paint_quad` stipples. Drive smooth 60 fps animation via `window.request_animation_frame()` (or a `16 ms` timer) only while the pill window is visible.
- **Window (`src/workspace.rs`):** Render the `44 px` title bar with `20×20` `svg()` `Silence Aperture` + centered Capsule `TabBar`, custom date-grouped `ListDelegate` rows with a `3 px` vertical stipple bar on the active row, `2 px` stipple vertical divider, borderless centered `Textarea` (`max_w 580 px`), inline `Delete?` confirmation in the detail header, and a solid-surface floating `rounded_full()` Capsule cleanup dock (with a `190×26` laminar `Stippled Terrain` `canvas()` capsule floating above it during cleanup).
- **Settings (`src/settings.rs`):** Arrange `Shortcuts`, `App`, `Corrections`, and `Your cleanup prompts` as a centered balanced 2×2 grid (`max_w 780 px`) of `rounded-2xl` `surface` cards using keycap recorder buttons, `rounded-xl` `canvas` textareas, Capsule segmented pickers, and an achromatic toggle switch.
- **Theme:** Define **Achromatic Void** (dark) and **Achromatic Paper** (light) as GPUI Kit theme JSON files so `background`/`canvas`, `surface`, `surfaceHover`, `foreground`, `fgStrong`, `muted`, `dim`, `border`, `borderStrong`, `selection`, and `ring` apply globally with zero stock blue or semantic color leaks.
- **Icons:** Rebuild `assets/icon.ico` from the updated SVGs — `assets/icon-small.svg` at `16`, `20`, and `24 px`, and `assets/icon.svg` at `32`, `40`, `48`, `64`, `128`, and `256 px`.
