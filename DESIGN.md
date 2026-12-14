---
name: MuscDuck
description: Gruvbox Dark controls for the Windows tray app
colors:
  BG_HARD: "#1D2021"
  BG_BASE: "#282828"
  SURFACE: "#3C3836"
  SURFACE_RAISED: "#504945"
  BORDER_COLOR: "#665C54"
  CONTROL_EDGE: "#827467"
  TEXT_PRIMARY: "#EBDBB2"
  TEXT_MUTED: "#A89984"
  TEXT_FAINT: "#928374"
  ACCENT: "#FAAC43"
  ACCENT_HOVER: "#FABD2F"
  ACCENT_PRESSED: "#D79921"
  ACCENT_SOFT: "#FAAC432E"
  ACCENT_SOFT_BORDER: "#FAAC4359"
  DANGER: "#FB4934"
  SUCCESS: "#B8BB26"
  SUCCESS_SOFT: "#B8BB261F"
  SUCCESS_SOFT_BORDER: "#B8BB2659"
typography:
  state:
    fontFamily: Jost
    fontSize: 22px
    fontWeight: 700
  heading:
    fontFamily: Jost
    fontSize: 15px
    fontWeight: 700
  field:
    fontFamily: Jost
    fontSize: 15px
    fontWeight: 500
  body:
    fontFamily: Jost
    fontSize: 14px
    fontWeight: 500
  action:
    fontFamily: Jost
    fontSize: 14px
    fontWeight: 700
  caption:
    fontFamily: Jost
    fontSize: 13px
    fontWeight: 500
  column:
    fontFamily: Jost
    fontSize: 13px
    fontWeight: 700
  meter:
    fontFamily: Iosevka
    fontSize: 13px
    fontWeight: 400
  log:
    fontFamily: Iosevka
    fontSize: 13px
    fontWeight: 400
    lineHeight: 1.3
  timing:
    fontFamily: Iosevka
    fontSize: 13px
    fontWeight: 700
  setting:
    fontFamily: Iosevka
    fontSize: 14px
    fontWeight: 700
  volume:
    fontFamily: Iosevka
    fontSize: 15px
    fontWeight: 700
rounded:
  rail: 2px
  small: 4px
  control: 6px
  pill: 999px
spacing:
  SP_1: 4px
  SP_2: 8px
  SP_3: 12px
  SP_4: 16px
components:
  button-primary:
    rounded: "{rounded.control}"
    padding: 8px 16px
    typography: "{typography.action}"
    backgroundColor: "{colors.BG_BASE}"
    textColor: "{colors.ACCENT}"
  button-primary-hovered:
    rounded: "{rounded.control}"
    padding: 8px 16px
    typography: "{typography.action}"
    backgroundColor: "{colors.ACCENT_HOVER}"
    textColor: "{colors.BG_HARD}"
  button-primary-pressed:
    rounded: "{rounded.control}"
    padding: 8px 16px
    typography: "{typography.action}"
    backgroundColor: "{colors.ACCENT_PRESSED}"
    textColor: "{colors.BG_HARD}"
  button-primary-disabled:
    rounded: "{rounded.control}"
    padding: 8px 16px
    typography: "{typography.action}"
    backgroundColor: "{colors.BG_HARD}"
    textColor: "{colors.TEXT_MUTED}"
  button-secondary:
    rounded: "{rounded.control}"
    padding: 8px 12px
    typography: "{typography.body}"
    backgroundColor: "{colors.SURFACE_RAISED}"
    textColor: "{colors.TEXT_PRIMARY}"
  button-secondary-hovered:
    rounded: "{rounded.control}"
    padding: 8px 12px
    typography: "{typography.body}"
    backgroundColor: "{colors.BORDER_COLOR}"
    textColor: "{colors.TEXT_PRIMARY}"
  button-secondary-pressed:
    rounded: "{rounded.control}"
    padding: 8px 12px
    typography: "{typography.body}"
    backgroundColor: "{colors.SURFACE}"
    textColor: "{colors.TEXT_PRIMARY}"
  button-secondary-disabled:
    rounded: "{rounded.control}"
    padding: 8px 12px
    typography: "{typography.body}"
    backgroundColor: "{colors.SURFACE}"
    textColor: "{colors.TEXT_FAINT}"
  tab-selected:
    rounded: "{rounded.control}"
    padding: 8px 12px
    typography: "{typography.action}"
    backgroundColor: "{colors.ACCENT}"
    textColor: "{colors.BG_HARD}"
  tab-selected-hovered:
    rounded: "{rounded.control}"
    padding: 8px 12px
    typography: "{typography.action}"
    backgroundColor: "{colors.ACCENT_HOVER}"
    textColor: "{colors.BG_HARD}"
  tab-selected-pressed:
    rounded: "{rounded.control}"
    padding: 8px 12px
    typography: "{typography.action}"
    backgroundColor: "{colors.ACCENT_PRESSED}"
    textColor: "{colors.BG_HARD}"
  tab-selected-disabled:
    rounded: "{rounded.control}"
    padding: 8px 12px
    typography: "{typography.action}"
    backgroundColor: "{colors.SURFACE_RAISED}"
    textColor: "{colors.TEXT_FAINT}"
  tab:
    rounded: "{rounded.control}"
    padding: 8px 12px
    typography: "{typography.action}"
    backgroundColor: "{colors.BG_HARD}"
    textColor: "{colors.TEXT_MUTED}"
  tab-hovered:
    rounded: "{rounded.control}"
    padding: 8px 12px
    typography: "{typography.action}"
    backgroundColor: "{colors.SURFACE_RAISED}"
    textColor: "{colors.TEXT_PRIMARY}"
  tab-pressed:
    rounded: "{rounded.control}"
    padding: 8px 12px
    typography: "{typography.action}"
    backgroundColor: "{colors.SURFACE}"
    textColor: "{colors.TEXT_PRIMARY}"
  tab-disabled:
    rounded: "{rounded.control}"
    padding: 8px 12px
    typography: "{typography.action}"
    backgroundColor: "{colors.BG_HARD}"
    textColor: "{colors.TEXT_FAINT}"
  picker-row:
    rounded: "{rounded.small}"
    padding: 4px 8px
    typography: "{typography.body}"
    textColor: "{colors.TEXT_PRIMARY}"
  picker-row-hovered:
    rounded: "{rounded.small}"
    padding: 4px 8px
    typography: "{typography.body}"
    backgroundColor: "{colors.SURFACE_RAISED}"
    textColor: "{colors.TEXT_PRIMARY}"
  picker-row-pressed:
    rounded: "{rounded.small}"
    padding: 4px 8px
    typography: "{typography.body}"
    backgroundColor: "{colors.BORDER_COLOR}"
    textColor: "{colors.TEXT_PRIMARY}"
  picker-row-disabled:
    rounded: "{rounded.small}"
    padding: 4px 8px
    typography: "{typography.body}"
    textColor: "{colors.TEXT_FAINT}"
  target-input:
    rounded: "{rounded.control}"
    padding: 8px 12px
    typography: "{typography.field}"
    backgroundColor: "{colors.BG_HARD}"
    textColor: "{colors.TEXT_PRIMARY}"
  target-input-hovered:
    rounded: "{rounded.control}"
    padding: 8px 12px
    typography: "{typography.field}"
    backgroundColor: "{colors.SURFACE}"
    textColor: "{colors.TEXT_PRIMARY}"
  target-input-disabled:
    rounded: "{rounded.control}"
    padding: 8px 12px
    typography: "{typography.field}"
    backgroundColor: "{colors.SURFACE}"
    textColor: "{colors.TEXT_FAINT}"
  power-switch:
    rounded: "{rounded.pill}"
    height: 32px
    backgroundColor: "{colors.SURFACE_RAISED}"
    width: 192px
    typography: "{typography.heading}"
  power-switch-hovered:
    rounded: "{rounded.pill}"
    height: 32px
    backgroundColor: "{colors.SURFACE_RAISED}"
    width: 192px
    typography: "{typography.heading}"
  power-switch-on:
    rounded: "{rounded.pill}"
    height: 32px
    backgroundColor: "{colors.ACCENT}"
    width: 192px
    typography: "{typography.heading}"
  power-switch-on-hovered:
    rounded: "{rounded.pill}"
    height: 32px
    backgroundColor: "{colors.ACCENT_HOVER}"
    width: 192px
    typography: "{typography.heading}"
  power-switch-on-disabled:
    rounded: "{rounded.pill}"
    height: 32px
    backgroundColor: "{colors.SURFACE_RAISED}"
    width: 192px
    typography: "{typography.heading}"
  power-switch-disabled:
    rounded: "{rounded.pill}"
    height: 32px
    backgroundColor: "{colors.BG_HARD}"
    width: 192px
    typography: "{typography.heading}"
  trigger-box:
    rounded: "{rounded.small}"
    size: 16px
    backgroundColor: "{colors.CONTROL_EDGE}"
  trigger-box-hovered:
    rounded: "{rounded.small}"
    size: 16px
    backgroundColor: "{colors.TEXT_MUTED}"
  trigger-box-checked:
    rounded: "{rounded.small}"
    size: 16px
    backgroundColor: "{colors.ACCENT}"
  trigger-box-checked-hovered:
    rounded: "{rounded.small}"
    size: 16px
    backgroundColor: "{colors.ACCENT_HOVER}"
  trigger-box-checked-disabled:
    rounded: "{rounded.small}"
    size: 16px
    backgroundColor: "{colors.SURFACE_RAISED}"
  trigger-box-disabled:
    rounded: "{rounded.small}"
    size: 16px
    backgroundColor: "{colors.SURFACE_RAISED}"
  slider-track:
    height: 4px
    rounded: "{rounded.rail}"
    backgroundColor: "{colors.ACCENT}"
  slider-track-hovered:
    height: 4px
    rounded: "{rounded.rail}"
    backgroundColor: "{colors.ACCENT_HOVER}"
  slider-track-dragged:
    height: 4px
    rounded: "{rounded.rail}"
    backgroundColor: "{colors.ACCENT_PRESSED}"
  session-ducking:
    backgroundColor: "{colors.ACCENT_SOFT}"
    rounded: "{rounded.small}"
    padding: 4px 8px
  session-ducked:
    backgroundColor: "{colors.SUCCESS_SOFT}"
    rounded: "{rounded.small}"
    padding: 4px 8px
  timing-knob:
    textColor: "{colors.TEXT_PRIMARY}"
    typography: "{typography.timing}"
    padding: 8px 4px
  button-ghost:
    rounded: "{rounded.control}"
    padding: 4px 8px
    typography: "{typography.caption}"
    textColor: "{colors.TEXT_MUTED}"
  button-progress:
    rounded: "{rounded.control}"
    padding: 4px 12px
    typography: "{typography.setting}"
    backgroundColor: "{colors.BG_BASE}"
    textColor: "{colors.TEXT_PRIMARY}"
  update-banner:
    backgroundColor: "{colors.SURFACE}"
    padding: 8px 16px
---

# Design System: MuscDuck

## Overview

**Creative North Star: "A Windows volume mixer"**

MuscDuck feels familiar to someone adjusting one app while listening to another. The state is the largest text in the window. The reason lines up under the state word. A single Auto ducking switch stays in the upper right on every tab, even when the controls scroll.

Keep feedback quiet and precise. Current volume sits immediately beside Music app. The requested fraction sits beside Duck to. In the [ducked example](docs/screenshots/issue-22/ducked.png), those readings are 20% and 25% respectively. Keeping each number beside its label makes the difference clear.

**Key Characteristics:**

- Flat controls grouped by spacing and changes in tone.
- Visible state words paired with color.
- Stable numeric readouts beside the controls they describe.

## Colors

The [Gruvbox Dark theme](crates/muscduck-app/src/theme.rs) defines the palette. Use its Rust names when discussing changes.

| Token | Where it appears |
| --- | --- |
| `BG_BASE` | Window body and unchecked boxes |
| `BG_HARD` | Header, tab strip, input and app lists, plus text on selected tabs |
| `SURFACE`, `SURFACE_RAISED` | Secondary button press and rest respectively. The latter also draws rules. |
| `BORDER_COLOR` | Resting button outlines, inactive knob track and disabled state dot |
| `CONTROL_EDGE` | Unchecked checkbox fills at rest and unfilled slider tracks. Keep at least 3:1 contrast against both `BG_HARD` and `BG_BASE`. |
| `TEXT_PRIMARY` | Main copy, normal state dot and knob pointer |
| `TEXT_MUTED`, `TEXT_FAINT` | Supporting labels, placeholders and inactive tabs use the former. Dial ticks use the latter. |
| `ACCENT` | Selected tab, Test Duck, checked controls, focus, volume values and active dial arc. Also the iced warning color. |
| `ACCENT_HOVER`, `ACCENT_PRESSED` | Hover and press feedback on primary controls |
| `ACCENT_SOFT`, `ACCENT_SOFT_BORDER` | Session causing a duck, with 18% fill and 35% outline. Text selection also uses 35%. |
| `SUCCESS_SOFT`, `SUCCESS_SOFT_BORDER` | Reduced music app with 12% fill and 35% outline. |
| `SUCCESS`, `DANGER` | TARGET and DUCKED use `SUCCESS`. The theme reserves `DANGER` for errors. |

## Typography

Jost Medium (500) is the default UI face. Jost Bold (700) marks hierarchy. Iosevka uses expanded stretch in both regular and bold weights. The [app bundles all four faces](crates/muscduck-app/src/main.rs).

| Size | Jost | Iosevka |
| --- | --- | --- |
| `TEXT_XL` (22 px) | Bold state word | |
| `TEXT_BASE` (15 px) | Bold section labels, Medium for the target field | Bold current volume |
| `TEXT_SM` (14 px) | Body copy, app names and controls. Bold for tabs and Test Duck. | Bold duck percentage and threshold |
| `TEXT_XS` (13 px) | Output device, hints, dial captions and table labels | PIDs, levels and log lines. Bold for dial values. |

Keep numbers and units together. The log sets a relative line height of 1.3. In expanded session details, long process names can break within a word to protect adjacent columns.

## Layout

Dimensions are logical pixels. The [window](crates/muscduck-app/src/app.rs) opens at 520 × 720 and resizes down to 380 × 560. Both sizes use the same layout. Keep the output device and navigation above the scrolling content.

- `SP_1` (4 px) connects labels to fields and separates neighboring tabs.
- `SP_2` (8 px) separates controls within a row and sets vertical padding on action buttons.
- `SP_3` (12 px) separates major Controls groups and sets vertical content padding.
- `SP_4` (16 px) sets horizontal content margins and the gap between Help sections.

[Controls](docs/screenshots/controls.png) pairs trigger choices across two equal columns. Checked triggers come first. Sort each group by its visible name. Show No session in `TEXT_MUTED` below a checked app only when its session is missing. Center paired choices vertically. Prefer unique display names and keep them on one line. A tooltip reveals the full name and process identifier. An odd final choice keeps its half width. The three timing controls share one row. At the minimum size, scroll the page to reveal the focused field or dial. Keep the app picker in the same scroll area.

[Sessions](docs/screenshots/sessions.png) gives the app name the flexible column. List music sessions first, configured triggers next and other apps last. Within each group, sort by app name and PID. Keep one row per session. Header and rows share insets and fixed widths for icon, state, level and role. Show PID at 460 px and wider. Shorten long names to one line. Hover over a name for full details or press Ctrl+I to show names and PIDs inline. Esc collapses details. Page Up and Page Down scroll the list by one viewport with a row of overlap. Home and End reach the first and last rows. Keep headings fixed. Use N/A for an unavailable meter and show “Level unavailable” on hover and in expanded details. Reserve −60 dB for measured levels at the display floor. Above the table, use two equal columns with a 16 px gap and no surrounding borders. Pair the bold music app name with its measured percentage in `ACCENT`. Put the playback status 4 px below. Pair Audio level with the threshold, then show the release condition beneath it. For Session activity, explain that silent sessions count. Use `TEXT_BASE` for both headings and `TEXT_XS` in `TEXT_MUTED` for both supporting lines. Keep the percentage visible when shortening long app names. Show missing trigger names on one line with Edit triggers. Inactive sessions still count as present. [Log](docs/screenshots/log.png) keeps Auto-scroll and Clear above its scrolling entries. [Help](docs/screenshots/help.png) limits the reading column to 640 px.

## Elevation & Depth

Use tonal layering. The header and app lists sit against the body in `BG_HARD`. A single rule separates detection from volume and timing. Keep shadows transparent with `Shadow::default()`. Nontransparent shadows can leave dark patches during partial repaints in tiny-skia. The theme tests guard this behavior.

## Shapes

Buttons, input and list wells share a 6 px corner radius. Checkboxes, picker rows and highlighted session rows use 4 px. The power switch has fully rounded ends. The status dot is a 12 px circle. Most outlines are 1 px, with heavier strokes for radio selection, slider handles and dial focus.

## Components

### Navigation and actions

The selected tab uses `BG_HARD` text over `ACCENT`. Test Duck uses an `ACCENT` outline and label at rest, leaving the filled switch prominent. Inactive tabs blend into the header until hover. Test Duck has 8 × 16 px padding, while tabs and secondary actions use 8 × 12 px (vertical × horizontal). Apply, Pick app and Clear use the secondary style. Clear becomes disabled when the log is empty.

Test Duck is available only for an applied music app with a confirmed session volume while ducking is on and idle. When unavailable, use a muted label on `BG_HARD` and explain the blocker on hover. Keep the state subtitle to one line. Show one trigger name, a count for multiple triggers, or a short next action. Hover reveals the full engine reason when available. Replace stale percentages with a short status beside Music app until Windows confirms the new reading.

### State and app selection

The state dot and uppercase word work together. Pair `TEXT_PRIMARY` with READY, `BORDER_COLOR` with DISABLED and `ACCENT` with DUCKING, DUCKED, HOLDING and RELEASING. The 64 × 32 px switch and its clickable Auto ducking on or Auto ducking off label share a fixed 192 px width. Tab or Shift+Tab draws a 1.5 px `ACCENT` outline around both. Clicking the switch or label clears the outline and keeps Space available. READY with Waiting for a trigger means automation is on and the music is at normal volume. The track changes from `ACCENT` to `SURFACE_RAISED` when off. Keep the output on one line beneath MuscDuck. When the full name is too wide, show the device type, then shorten it with an ellipsis if necessary. Hover reveals the full output name.

The Music app field uses `BG_HARD` at rest and `SURFACE` on hover. Only focus draws a 1 px `ACCENT` outline. Checkboxes use flat fills without outlines. Unchecked boxes use `CONTROL_EDGE` and brighten to `TEXT_MUTED` on hover. Checked boxes use `ACCENT` and `ACCENT_HOVER` with a `BG_HARD` checkmark. Enter applies the name. Escape closes the picker. Each trigger choice includes its 16 px checkbox, optional icon, label and clickable padding. The two detection modes use radio buttons. Audio level pairs the threshold with its release condition. At -48 dB, show Releases below -51 dB. When the cutoff is at or below the meter floor, show Releases when inactive.

### Sliders and timing knobs

Sliders use a 4 px track and a circular handle with a 7.5 px radius. While dragging, the filled track uses `ACCENT_PRESSED` and the handle uses `ACCENT` with a `TEXT_PRIMARY` outline.

The [rotary knob](crates/muscduck-app/src/rotary_knob.rs) reserves 84 px above the value and caption. Eleven ticks span 270 degrees. The 6 px active arc grows to 8.5 px during drag. Tab or Shift+Tab draws a 1.5 px outline inset by 4 px around the whole control. Clicking, dragging or adjusting the knob with the wheel clears its outline. Preserve vertical drag, Shift-drag, wheel adjustment and double-click reset.

### Keyboard and session feedback

Ctrl+Tab and Ctrl+Shift+Tab cycle through views. Tab and Shift+Tab reach Auto ducking on every tab. Space toggles the focused switch. Controls also includes the target field and timing knobs in that order. Keep the focus outline visible after scrolling. In Sessions, use TRIGGER for configured apps. When measured volume falls below the music app’s captured starting volume at displayed precision, change each confirmed reduced music session from TARGET to DUCKED on a green row. Compare each session against its own volume before MuscDuck first wrote to it. When current music session percentages differ, display Mixed in Sessions and Mixed volumes in Controls. Show each measured volume in session details. In Audio level mode, highlight each triggering app’s highest active reading in amber, including exact ties. In Session activity mode, highlight all active sessions of each triggering app. During Hold and Release only the reduced music app stays highlighted. Use `TEXT_PRIMARY` for PIDs, inactive states, unavailable levels and expanded details on highlighted rows. Keep text contrast at or above 4.5:1 against the rendered row background. Missing or unavailable readings get guidance in place of a percentage.

## Do's and Don'ts

### Do:

- **Do** keep the current volume and the Duck to percentage separately labeled.
- **Do** preserve the 16 px content margins across tabs.
- **Do** check that long session names stay clear of State and that focused timing values remain visible at 380 × 560.

### Don't:

- **Don't** wrap each group in a bordered card or add drop shadows.
- **Don't** use color alone to identify the current state or the session causing a duck.
- **Don't** shrink the timing controls to fit a long app list. Let the page scroll.
