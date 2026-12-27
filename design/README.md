# OpenFree design spec

What the app looks like today, element by element, alongside the locked-in reimagined design in the **Your change** column. An empty cell means keep it.

Everything in the **Now** column was captured from the running app at 150% scaling. Sizes are in logical pixels, so they are 1.5 times larger in the pictures.

## What must not change

- The pill never takes focus or blocks the cursor. Otherwise the paste lands in the wrong place.
- Light, dark and system themes all have to work.
- Every action has a visible button. Nothing appears only on hover.
- Icons in the app come from [Lucide](https://lucide.dev/icons). Any Lucide icon can be used, and so can your own SVG.

## Locked design direction

- **Polarity:** **Achromatic Void** (dark) and **Achromatic Paper** (light) — 0% chroma with WCAG-compliant neutral contrast, except semantic `danger` reserved strictly for the permanent Delete confirmation dialog.
- **App icon:** **Silence Aperture** — grain-free bold ring for `16–32 px` (`icon-small.svg`), coarser `3×3` grain on a `4 px` grid for `40–256 px` (`icon.svg`). Rendered in-app with `img()` from bundled PNGs, never `svg()`.
- **Dictation pill:** **Stippled Terrain** — `Capsule` (`rounded-full`), `2 px` stipple grain tucked beneath 7 occluded `PathBuilder` horizon ridges, mathematically shaped to the capsule ends (no `overflow_hidden` assumption), no drop shadow, and achromatic Lucide icons for peripheral state recognition.
- **Window & Settings:** Soft rounded geometry, quiet `2 px` vertical stipple column divider, crisp high-contrast selected row (no edge bar), centered borderless editor with a wrapping solid-surface floating cleanup dock, preserved permanent-delete warning dialog, and balanced 2×2 tonal Settings cards.

## 1. App icon

| Element | Now | Your change |
| --- | --- | --- |
| Large, 40 px and up | [`assets/icon.svg`](../assets/icon.svg): white text cursor, four dark sound bars, orange tile | **Silence Aperture** ([`assets/icon.svg`](../assets/icon.svg)): coarser deterministic `3×3` grain on a `4 px` grid (`#FFFFFF` at 100% and 46% opacity) so `40–48 px` stays crisp instead of turning to gray mush, carved by a centered `r=14.5` `#050506` void and bold `2.6` `#FFFFFF` ring. Used at `40, 48, 64, 128, 256 px` in `assets/icon.ico`. |
| Small, 16 to 32 px | [`assets/icon-small.svg`](../assets/icon-small.svg): same idea with two bars, on whole pixels | **Silence Aperture (small)** ([`assets/icon-small.svg`](../assets/icon-small.svg)): grain-free bold `#FFFFFF` ring (`r=4.1`, `2.2` stroke) on `#0A0A0C` with a crisp `1 px` `#8A8A94` border so it never reads as a gear/QR code or vanishes on a dark taskbar. Used at `16, 20, 24, and 32 px` in `assets/icon.ico`. |
| Colors | Tile `#F26430`, cursor `#FFFFFF`, bars `#2A1710` | Large: `#050506` tile, `#FFFFFF` grain & ring, `#8A8A94` border at `55%` opacity. Small: `#0A0A0C` tile, `#FFFFFF` ring, solid `#8A8A94` `1 px` border (no orange). |
| Tile corner | 15 on a 64 grid | `14` on a 64 grid (`3.5` on the 16 grid), border inset half-stroke. |

<img src="../assets/icon.svg" width="128"> <img src="../assets/icon.svg" width="48"> <img src="../assets/icon-small.svg" width="24"> <img src="../assets/icon-small.svg" width="16">

**Resolved from review:** removed grain at `16–32 px`, coarsened grain to `3×3` on `4 px` grid for `40–256 px`, strengthened the outer rim (`#8A8A94`) so tiles stay legible on dark taskbars, and specified `img()` (bundled PNGs) for in-app logos because GPUI's `svg()` renders monochrome masks only.

## 2. The pill

![Every pill state, dark and light](screens/pill-states.png)

| Element | Now | Your change |
| --- | --- | --- |
| Position | Bottom center of the main screen, 72 above the bottom edge | Keep. |
| Shape | 36 tall, fully round, 16 side padding, 8 between icon and text, at most 380 wide | **Capsule** (`rounded-full`), `44 px` tall, `336 px` standard width (`372–380 px` max for long problem text), zero outer padding. **Geometry clipping:** GPUI's `overflow_hidden` clips to a rectangle, so every ridge polygon and `2×2` stipple quad must be clipped in draw math to the capsule contour `y_top(x) / y_bot(x)` (`R = 22 px`; inside end caps `half_h = sqrt(R² - dx²)`). |
| Surface | `popover` fill, 1 px `border` outline, no shadow | `canvas` fill (`#050506` Void / `#FAFAFA` Paper), crisp `1 px` `borderStrong` outline (`rgba(255,255,255,0.28)` Void / `rgba(0,0,0,0.24)` Paper), **no drop shadow** (keeps the `380 × 56` non-focus-stealing window so clicks around the pill are never blocked). |
| Text | 14 px, regular | `12 px` medium system sans (`Segoe UI`), paired with monochrome Lucide state icons; zero text during `Listening`. |
| Motion | Appears and disappears at once. Only the bars and the spinner move | Smooth 60 fps while visible (`window.request_animation_frame()` or `16 ms` timer only while the pill window is open), stopping immediately when hidden. **Reduced motion:** check Windows `SPI_GETCLIENTAREAANIMATION` (`SystemParametersInfoW`); when animations are off, render static non-scrolling geometry and stop continuous frame loops (see per-state table below). |

| State | Icon | Text | Stays for | Your change |
| --- | --- | --- | --- | --- |
| Listening | 12 bars that follow your voice, each 2 wide and up to 16 tall | Listening | while you talk | **Stippled Terrain:** 7 occluded `PathBuilder` horizon ridges filled with `canvas` and stroked with `fgStrong` (`1.5 px` front, `1.0 px` back, `42%→100%` alpha), carrying a live `2×2` stipple-grain shadow band tucked beneath each crest (clamped inside capsule contour). No label. *Reduced motion:* static non-scrolling 7 ridges with fixed stipple positions whose peak height updates directly from voice level. |
| Writing | Spinner | Writing | until done | Synchronized laminar travelling sine waves with a `canvas` knockout plaque holding centered `Writing`. *Reduced motion:* static flat laminar waves + `Writing`, no animation loop. |
| Pasted | Check, `success` | Pasted | 0.9 s | Single razor-flat horizon line with monochrome Lucide **Check** (`fgStrong`) + `Pasted` centered in a `canvas` plaque. |
| Copied | Copy | Copied, press Ctrl+V | 3.5 s | Twin horizontal rails (`9 px` from top/bottom, shaped to capsule) with `2×2` stipple ticks framing monochrome Lucide **Copy** (`fgStrong`) + `Copied, press Ctrl+V`. |
| Nothing heard | Mic, `muted` | Nothing heard | 1.6 s | Quiet muted bottom horizon with monochrome Lucide **Mic** (`muted`) + `Nothing heard`. *Reduced motion:* flat static line, no tremor. |
| Problem | Circle alert, `danger` | What went wrong | 5 s | Clipped square-wave fault-line ridge along the top edge (`fgStrong`, shaped to capsule) with monochrome Lucide **CircleAlert** (`fgStrong`) + error text. |

## 3. The window

![Dictations, dark](screens/window-dark.png)
![Dictations, light](screens/window-light.png)

| Element | Now | Your change |
| --- | --- | --- |
| Size | Opens at 940 × 620, no smaller than 720 × 460 | Keep (`rounded-2xl` outer corners when framed). |
| Title bar | 34 tall, same color as the page, no outline, no app name | `44 px` tall on `canvas`, whisper `1 px` bottom `border`; left side holds `20×20` **Silence Aperture** rendered via `img()` from a bundled `40 px` PNG of `assets/icon-small.svg` + `OpenFree` (`14 px` medium). |
| Tabs | Segmented control in the title bar: Dictations, Settings. Known problem: the "g" in Settings is slightly cut off | Centered **Capsule** (`rounded-full`) segmented control on `surface` with `1 px` `border`; active tab inverted (`fgStrong` fill, `canvas` text). Generous horizontal padding (`16 px` each side) so "Settings" never clips. |
| Left column | 288 wide, 1 px divider | `268 px` wide, separated from the editor by a **2 px vertical stipple rule** (`2×2` dots every `6 px`, inset `16 px` top/bottom). |
| Search | Small field, search icon, clear button | `36 px` tall **Capsule** (`rounded-full`) input on `surface` with `1 px` `border`, Lucide search icon, visible `×` clear button when non-empty. |
| List row | One line of text at 14 px, date below at 12 px, star when pinned | Date-grouped (`Today`, `Yesterday`, `Dec 20`) with `muted` group headings (`≥ 4.5:1`); `rounded-xl` (`12 px`) rows, 1-line truncated preview (`12 px` medium), time · cleanup level below (`12 px` `muted`), right-aligned Lucide star when pinned. |
| Selected row | `list active` fill, no outline | **No edge bar** (follows GPUI Kit guidelines). Distinct high-contrast surface: `#222227` fill + `1 px` `#62626C` outline in Void, `#E4E4E8` fill + `1 px` `#86868F` outline in Paper, with `fgStrong` semibold title. Hover on other rows: `surfaceHover` fill, no outline; a selected row looks the same under the pointer. |
| Detail line | Date, word count, cleanup level, in `muted` | Keep on the left of a quiet top row inside the writing room (`Today, 8:04 PM · 16 words · Raw`). |
| Pin, Delete | Small ghost buttons. Pin has a star, Delete has no icon | Visible `rounded-full` outlined buttons on the right of the detail line (`Pin` with Lucide star icon; `Delete` outlined in `border`). No hover-only actions. |
| Editor | Fills the space, 1 px outline, gray ring when focused | Borderless centered reading sheet (`max-w 580 px`), `17 px` (`1.68` line-height) directly on `canvas`, generous breathing room (`24–32 px` sides, bottom clearance for floating dock). Focus ring uses WCAG `≥ 3:1` token. |
| Cleanup levels | Small outline buttons: Raw, Light, Clean, Polished, then your prompts. The current one is filled | Inside a **floating cleanup dock** centered `16 px` above the bottom edge (solid `surface` fill, `1 px` `borderStrong`, soft shadow — no CSS backdrop-blur). Active level inverted (`fgStrong` fill, `canvas` text). **Wrapping:** use `rounded-[22px]` (`rounded-full` on 1 row, cleanly tall-rounded when wrapped). Left cleanup group (`Raw`, `Light`, `Clean`, `Polished`, plus user prompts) uses `flex_wrap`, while right `Undo` + `Copy` stays `flex_none` bottom-right so controls never clip at the `720 px` (~`450 px` editor) minimum width. |
| Undo cleanup | Small ghost button, dimmed when there is nothing to undo | Visible `Undo` button with icon inside the right `flex_none` dock cluster, separated from cleanup levels by a subtle `1 px` vertical divider; dimmed when disabled. |
| Copy | Small button, copy icon | Solid inverted `Copy` **Capsule** button (`fgStrong` fill, `canvas` text, Lucide copy icon) anchored on the right end of the dock. |

Other states:

| State | Picture | Your change |
| --- | --- | --- |
| No dictations yet | [window-empty-dark.png](screens/window-empty-dark.png) | Centered serene stack: `56×56` **Silence Aperture** rendered via `img()` from a bundled `128 px` PNG of `assets/icon.svg`, calm `180×26` **Stippled Terrain** capsule preview (static under reduced motion), `18 px` headline `Hold [Ctrl+Shift+Space] and talk` (shortcut rendered as a soft `rounded-lg` keycap), quiet `12 px` `muted` subtitle. |
| Searching | [window-search-dark.png](screens/window-search-dark.png) | Live-filtered date-grouped rows inside the `268 px` column with visible `×` clear button in the Capsule search field; `muted` `No matches found` when empty. |
| Cleaning up: spinner in the button, other model levels dimmed | [window-cleaning-dark.png](screens/window-cleaning-dark.png) | Active button shows `Cleaning…` while other model buttons dim; a sleek `190×26` laminar **Stippled Terrain** Capsule (`5` ridges, `2 px` stipple, static under reduced motion) floats immediately above the cleanup dock until finished. |
| Confirming a delete | [window-delete-dark.png](screens/window-delete-dark.png) | **Keep the existing confirmation `AlertDialog`** (`"Delete this dictation?"`, `"It can’t be brought back."`, destructive `Delete` button using semantic `danger` `#F87171` dark / `#DC2626` light) so permanent deletion keeps its clear warning. |

## 4. Settings

![Settings, top](screens/settings-top-dark.png)
![Settings, bottom](screens/settings-bottom-dark.png)

Light versions: [top](screens/settings-top-light.png), [bottom](screens/settings-bottom-light.png).

| Element | Now | Your change |
| --- | --- | --- |
| Layout | One scrolling column, at most 640 wide, on the left | Centered balanced **2×2 grid** (`max-w 780 px`, `16 px` gap, collapses to 1 column when narrow) of soft `rounded-2xl` tonal cards (`surface` fill, `1 px` `border`, `20 px` padding). |
| Sections | Shortcuts, Text, App. 32 apart, headings semibold | Four distinct cards: **Shortcuts**, **App**, **Corrections**, and **Your cleanup prompts** (`14 px` semibold headings). |
| Shortcuts | Two columns. Each is a button; press it, then the new keys | Four stacked label + keycap rows inside the Shortcuts card; buttons use `rounded-lg` monospace keycaps on `canvas` with `borderStrong`, inverting (`fgStrong`/`canvas`) with `Press new keys, or Esc` while recording. |
| Corrections, cleanup prompts | Text boxes of 5 and 4 lines, with help below | Dedicated cards with `rounded-xl` `5`-line monospace `Textarea` fields on `canvas` fill (`1 px` `border`), `12 px` `muted` help text below (`≥ 4.5:1` contrast). |
| Theme, days kept | Radio buttons in a row | Smooth **Capsule** (`rounded-full`) segmented pickers on `canvas` with `1 px` `border`; active choice inverted (`fgStrong`/`canvas`). |
| Start with Windows | Switch | Smooth achromatic **Capsule** toggle switch (`fgStrong` track / `canvas` thumb when on, `canvas` track / `muted` thumb when off). |

## 5. Colors

**Achromatic Void (Dark)** and **Achromatic Paper (Light)** — 0% chroma soft tonal stepping replacing stock neutral/blue GPUI Kit defaults. All text tokens meet WCAG AA (`≥ 4.5:1`) and focus/selection states meet non-text contrast (`≥ 3:1`). Semantic `danger` is kept strictly for the permanent Delete confirmation dialog.

| Name | Used for | Dark | Light | Your change |
| --- | --- | --- | --- | --- |
| `background` (`canvas`) | Window, pill, editor desk, Settings inputs | `#0A0A0A` | `#FFFFFF` | `#050506` (Void) / `#FAFAFA` (Paper) |
| `surface` | Cards, search pill, tab shell, floating dock | — | — | `#0D0D0F` (Void) / `#FFFFFF` (Paper) |
| `foreground` | Body text, editor prose | `#FAFAFA` | `#0A0A0A` | `#F4F4F5` (Void) / `#111113` (Paper) |
| `fgStrong` | Focal inverted buttons, icon ring, terrain crests | — | — | `#FFFFFF` (Void) / `#000000` (Paper) |
| `muted` | Dates, group headers, metadata, help text, secondary buttons | `#A3A3A3` | `#737373` | `#9A9AA0` (Void, `~7.0:1`) / `#5C5C62` (Paper, `~6.4:1`). Replaces the removed `dim` token. |
| `border` | Whisper hairlines, card/input edges | `#262626` | `#E5E5E5` | `rgba(255,255,255,0.12)` / `rgba(0,0,0,0.12)` |
| `borderStrong` | Floating dock, pill, keycaps, pinned pill | — | — | `rgba(255,255,255,0.28)` / `rgba(0,0,0,0.24)` |
| `popover` | Pill, dialogs | `#0A0A0A` | `#FFFFFF` | `canvas` for pill, `surface` for docks/dialogs. |
| `list active` | Selected row | `#1E40AF` at 20% | `#BFDBFE` at 20% | `#222227` fill + `1 px` `#62626C` outline (Void) / `#E4E4E8` fill + `1 px` `#86868F` outline (Paper), zero blue, no edge bar. |
| `surfaceHover` | Row or ghost button under the pointer | — | — | `#16161A` (Void) / `#EFEFF1` (Paper), no outline. Fainter than the selected row, so the two never look alike. |
| `tab bar` | Behind the tabs | `#171717` | `#F5F5F5` | `surface` with `1 px` `border`. |
| `tab active` | Current tab | `#0A0A0A` | `#FFFFFF` | Inverted: `fgStrong` fill, `canvas` text. |
| `selection` | Selected text | `#1D4ED8` at 30% | `#55A0FC` at 30% | `rgba(255,255,255,0.22)` (Void) / `rgba(0,0,0,0.18)` (Paper) (zero blue). |
| `ring` | Keyboard focus | `#737373` | `#A3A3A3` | `#8E8E98` (Void, `~5.6:1`) / `#52525B` (Paper, `~7.5:1`) — passes `≥ 3:1` non-text contrast. |
| `success` | Pasted | `#4ADE80` | `#22C55E` | Monochrome Lucide `Check` + `Pasted` in `fgStrong` on `canvas` (no green). |
| `danger` | Problems, permanent delete | `#F87171` | `#EF4444` | Pill uses monochrome Lucide `CircleAlert` + fault ridge in `fgStrong`. Keep `#F87171` (dark) / `#DC2626` (light) strictly on the permanent Delete confirmation dialog button. |

## 6. Type and shape

| Element | Now | Your change |
| --- | --- | --- |
| Font | The Windows system font, Segoe UI | Keep `Segoe UI` (system sans) for UI & editor prose; use monospace for keyboard shortcuts, Corrections/Prompts textareas, and tabular numeric readouts. |
| Sizes | 18 empty state, 16 headings and editor, 14 most text, 12 dates | `18 px` empty-state headline, `17 px` editor (`1.68` line-height), `14 px` card headings & brand, `12–13 px` controls, rows, and metadata. |
| Corners | 6 for controls, 8 for dialogs, fully round for the pill | Smooth ladder: `16 px` (`rounded-2xl`) cards & window frame, `22 px` (`rounded-[22px]`) wrapping cleanup dock, `12 px` (`rounded-xl`) rows & textareas, `8 px` (`rounded-lg`) keycaps, **Capsule** (`rounded-full`) for pill, tabs, search, single-line dock, and action pills. |
| Spacing | Steps of 4: 4, 8, 12, 16, 24, 32 | Keep 4 px grid; use the `2 px` vertical stipple rule strictly as the sidebar/editor column divider. |

## 7. Anything else

| Where | Your change |
| --- | --- |
| Full-window noise | Intentionally skipped repeating background-image noise in GPUI; surgical `2 px` stipple column divider and live `canvas()` terrain strips keep reading calm and rendering cheap. |
| Floating dock surface | Solid `surface` fill + `borderStrong` + shadow (no CSS `backdrop-filter: blur`), so it maps 1:1 to GPUI. |
| Title bar clipping | Extra horizontal padding on Capsule tabs fixes the slightly clipped "g" in `Settings`. |
| Accessibility & reduced motion | Removed `dim` token so all `12 px` text uses `muted` (`≥ 6.4:1`); raised `ring` (`≥ 5.6:1`); respected Windows `SPI_GETCLIENTAREAANIMATION`; kept monochrome Check/Copy/Mic/CircleAlert icons in pill; preserved permanent Delete warning dialog. |

## For whoever builds it

- **Pill (`src/overlay.rs`):** Keep the existing `380 × 56` `WS_EX_NOACTIVATE` transparent popup window with **no drop shadow**. Replace the 12 bar `div`s with a GPUI `canvas()` element painting the `44 px` tall capsule (`rounded_full`, `1 px` `borderStrong`, `canvas` fill). Because GPUI's `overflow_hidden` clips to a rectangle, mathematically clamp every ridge polygon and `2×2` stipple quad inside the capsule ends `y_top(x) / y_bot(x)` (`R = 22 px`, `half_h = sqrt(R² - dx²)`). Overlay monochrome Lucide icons (`Check`, `Copy`, `Mic`, `CircleAlert`) in terminal/problem states. Respect Windows `SPI_GETCLIENTAREAANIMATION` via `SystemParametersInfoW` for reduced motion. Drive 60 fps animation only while the pill is visible and animations are enabled.
- **Window (`src/workspace.rs`):** Render the `44 px` title bar with `20×20` `img()` logo (bundled `40 px` PNG from `assets/icon-small.svg`) + centered Capsule `TabBar`, custom date-grouped `ListDelegate` rows (no edge bar; `#222227` + `#62626C` Void / `#E4E4E8` + `#86868F` Paper when selected), `2 px` stipple vertical column divider, borderless centered `Textarea` (`max_w 580 px`), existing permanent Delete `AlertDialog` with semantic `danger`, and a solid-surface floating `rounded-[22px]` cleanup dock whose left cleanup chips `flex_wrap` while `Undo` + `Copy` stays `flex_none` bottom-right. Empty state renders `56×56` `img()` logo (bundled `128 px` PNG from `assets/icon.svg`) + `180×26` `Stippled Terrain` capsule preview.
- **Settings (`src/settings.rs`):** Arrange `Shortcuts`, `App`, `Corrections`, and `Your cleanup prompts` as a centered balanced 2×2 grid (`max_w 780 px`) of `rounded-2xl` `surface` cards using keycap recorder buttons, `rounded-xl` `canvas` textareas, Capsule segmented pickers, and an achromatic toggle switch.
- **Theme:** Define **Achromatic Void** (dark) and **Achromatic Paper** (light) as GPUI Kit theme JSON files with zero blue leaks, using the contrast-verified `muted`, `list active`, `surfaceHover`, `borderStrong`, `selection`, and `ring` values in Section 5 (keeping `danger` strictly for the permanent Delete dialog).
- **Icons:** Rebuild `assets/icon.ico` using `assets/icon-small.svg` at **`16, 20, 24, and 32 px`** and `assets/icon.svg` at **`40, 48, 64, 128, and 256 px`**, plus bundled PNGs (`40 px` small, `128 px` large) for in-app `img()` rendering.
