---
name: Funkstrom
description: The front panel of a broadcast transmitter — anodised fascia, bone silkscreen, one amber signal lamp.
colors:
  amber: "#ffb020"
  amber-deep: "#b26e06"
  alarm: "#ff6a4d"
  lamp-off: "#3a4038"
  lamp-bezel: "#0a0c0a"
  bevel: "#10130f"
  bevel-press: "#7d4d04"
  slot: "#343a34"
  ident-ink: "#767d72"
  veil: "rgb(0 0 0 / 0.24)"
  ground: "#161917"
  panel: "#1b1f1c"
  rail: "#222723"
  well: "#0e1110"
  groove: "#0c0f0d"
  edge: "#2e342f"
  edge-high: "#3d453e"
  bone: "#e9e5d9"
  bone-dim: "#a2a79a"
  bone-faint: "#8d9386"
  sheen: "rgb(255 255 255 / 0.035)"
typography:
  display:
    fontFamily: "Archivo, ui-sans-serif, system-ui, -apple-system, 'Segoe UI', sans-serif"
    fontSize: "clamp(1.6rem, 4.6vw, 3.75rem)"
    fontWeight: 700
    lineHeight: 1.02
    letterSpacing: "-0.025em"
  display-long:
    fontFamily: "Archivo, ui-sans-serif, system-ui, -apple-system, 'Segoe UI', sans-serif"
    fontSize: "clamp(1.4rem, 3.1vw, 2.35rem)"
    fontWeight: 700
    lineHeight: 1.08
    letterSpacing: "-0.015em"
  display-compact:
    fontFamily: "Archivo, ui-sans-serif, system-ui, -apple-system, 'Segoe UI', sans-serif"
    fontSize: "clamp(1.5rem, 7.4vw, 2rem)"
    fontWeight: 700
    lineHeight: 1.02
    letterSpacing: "0.01em"
  title:
    fontFamily: "Archivo, ui-sans-serif, system-ui, -apple-system, 'Segoe UI', sans-serif"
    fontSize: "0.875rem"
    fontWeight: 600
    lineHeight: 1.5
    letterSpacing: "0.04em"
  body:
    fontFamily: "Archivo, ui-sans-serif, system-ui, -apple-system, 'Segoe UI', sans-serif"
    fontSize: "0.9375rem"
    fontWeight: 400
    lineHeight: 1.5
    letterSpacing: "0em"
  label:
    fontFamily: "Archivo, ui-sans-serif, system-ui, -apple-system, 'Segoe UI', sans-serif"
    fontSize: "0.6875rem"
    fontWeight: 600
    lineHeight: 1.5
    letterSpacing: "0.18em"
  micro:
    fontFamily: "Archivo, ui-sans-serif, system-ui, -apple-system, 'Segoe UI', sans-serif"
    fontSize: "0.5625rem"
    fontWeight: 600
    lineHeight: 1.5
    letterSpacing: "0.16em"
  legend-key:
    fontFamily: "Archivo, ui-sans-serif, system-ui, -apple-system, 'Segoe UI', sans-serif"
    fontSize: "0.8125rem"
    fontWeight: 700
    lineHeight: 1.5
    letterSpacing: "0.2em"
  measure:
    fontFamily: "Archivo, ui-sans-serif, system-ui, -apple-system, 'Segoe UI', sans-serif"
    fontSize: "1rem"
    fontWeight: 600
    lineHeight: 1
    letterSpacing: "0.02em"
    fontFeature: "tabular-nums"
  url:
    fontFamily: "ui-monospace, 'SFMono-Regular', Menlo, Consolas, monospace"
    fontSize: "0.75rem"
    fontWeight: 400
    lineHeight: 1.5
    letterSpacing: "0em"
rounded:
  none: "0"
  thumb: "1px"
  key: "3px"
  lamp: "50%"
spacing:
  gutter: "24px"
  gutter-compact: "16px"
  row: "16px"
  bay: "13px"
  strip: "7px"
  hair: "9px"
components:
  transport-key:
    backgroundColor: "{colors.rail}"
    textColor: "{colors.bone}"
    typography: "{typography.legend-key}"
    rounded: "{rounded.key}"
    padding: "13px 22px 11px"
    height: "50px"
    width: "136px"
  transport-key-pressed:
    backgroundColor: "{colors.amber}"
    textColor: "{colors.well}"
    typography: "{typography.legend-key}"
    rounded: "{rounded.key}"
    padding: "13px 22px 11px"
    height: "50px"
    width: "136px"
  band-key:
    backgroundColor: "{colors.rail}"
    textColor: "{colors.bone}"
    typography: "{typography.title}"
    rounded: "{rounded.key}"
    padding: "8px 11px"
  band-key-active:
    backgroundColor: "rgb(255 176 32 / 0.09)"
    textColor: "{colors.amber}"
    typography: "{typography.title}"
    rounded: "{rounded.key}"
    padding: "8px 11px"
  copy-key:
    backgroundColor: "transparent"
    textColor: "{colors.bone-dim}"
    typography: "{typography.label}"
    rounded: "{rounded.key}"
    padding: "8px 0 7px"
    width: "84px"
  copy-key-copied:
    backgroundColor: "transparent"
    textColor: "{colors.amber}"
    typography: "{typography.label}"
    rounded: "{rounded.key}"
    padding: "8px 0 7px"
    width: "84px"
  monitor-well:
    backgroundColor: "{colors.well}"
    textColor: "{colors.bone-faint}"
    rounded: "{rounded.none}"
  odometer:
    backgroundColor: "{colors.well}"
    textColor: "{colors.bone}"
    typography: "{typography.measure}"
    rounded: "{rounded.none}"
    padding: "4px 7px 3px"
---

# Design System: Funkstrom

## Overview

**Creative North Star: "The Transmitter Front Panel"**

The listener page is a machined fascia, not a web page. One plate of anodised graphite-green is divided into bays by 1px grooves, and every word on it is engraved rather than printed: uppercase Archivo at 0.16–0.22em tracking, bone on graphite. Nothing floats, nothing is carded, nothing is glass. The single exception to the quiet is deliberate — while the stream is being received the monitor well's frame carries amber, the transport key holds its amber fill, and the emitter's arcs breathe outward from the ident. That is the page's entire vocabulary of emphasis, and it is reserved for the fact that music is playing.

Density is instrument-like: a rail of gauges at the top (lamp, odometer, listener segments), a thin model line, then the dominant move — a square recessed monitor beside the readout at up to 3.75rem — then a band table with real columns and real measurements. Spacing is tight inside a bay and generated by grooves between bays, so the eye reads one continuous machine rather than a stack of sections. The palette is chosen for a dim room at night on a phone: ground and panel differ by almost nothing, and the rail and the well carry the tonal steps instead.

The world rejects the internet-radio category default outright: no album-art hero over a dark gradient, no floating glass player bar, no rounded cards, no shadows cast onto a page. Depth is carved inward (inset bezels, recessed wells) or never claimed at all.

**Key Characteristics:**
- Anodised graphite-green fascia; bone silkscreen; exactly one amber signal.
- Bays separated by 1px grooves with a 1px sheen beneath; no cards, no gutters, no floating panels.
- Engraved uppercase legends at 0.16–0.22em; tabular numerals everywhere a number moves.
- One authored motion — the emitter arc pulse — plus a 260ms odometer roll.
- Rectangular bevelled keys on a 3px radius; pills and round buttons do not exist.
- Browser surfaces (selection, caret, scrollbar, focus ring, link underline) themed from the palette.

## Colors

A machined dark palette: four near-black graphite steps for the metal, three bone steps for engraving, one amber for the signal, one alarm red for error text only, and six mechanical shades for the parts a listener never names but always sees — lamp sockets, key bevels, meter slots, ident ink.

### Primary
- **Signal Amber** (#ffb020): the only accent. It marks what is live — the on-air lamp, the pressed transport key, the active band key, lit meter segments, the fader fill, the monitor frame while receiving, the focus ring, the text selection, and the caret. Its rarity is what makes it read as a lamp.
- **Signal Pressed** (#b26e06): the amber's mechanical shadow. Used as the monitor frame colour while receiving, the border of a pressed key, the active band border, the lit-segment bezel, and the underline a link takes on hover.

### Neutral
- **Graphite Ground** (#161917): the page behind the fascia and the scrollbar track. Also the `theme-color`.
- **Fascia Panel** (#1b1f1c): the unit itself. The difference from the ground is small by design; the panel is a plate, not a surface lifted off the page.
- **Rail Strip** (#222723): the masthead rail, bay header strips, and the face of every key. Anything raised off the panel is rail.
- **Monitor Well** (#0e1110): the recessed picture well, the odometer window, and the text colour on amber fills.
- **Machined Groove** (#0c0f0d): every bay separator, the seam between the well bay and the readout bay, and the tuned-line rule.
- **Hairline Edge** (#2e342f): the fascia's outer edge, band row separators, and the 1px inner bezel of the well and odometer.
- **Raised Edge** (#3d453e): the border of a key at rest and the scrollbar thumb. Slightly lighter than the hairline because it must read as a moulding.
- **Lamp Socket** (#3a4038): the unlit body of every lamp — the rail's on-air lamp and each key's lamp. A lamp at rest is this colour, never a dimmed amber.
- **Lamp Bezel** (#0a0c0a): the 1px inset ring inside a lit lamp or a lit key lamp, which is what keeps amber from bleeding into the rail.
- **Key Bevel** (#10130f): the 2px bottom bevel on the transport key and every band key — the physical edge that makes the key read as a key.
- **Bevel Pressed** (#7d4d04): that same bevel while the transport key holds its amber fill; a pressed key keeps its edge instead of losing it.
- **Meter Slot** (#343a34): the empty listener-meter segment — a punched slot, not a grey bar.
- **Ident Ink** (#767d72): the emitter ident's linework in the no-artwork fallback. Decoration only: it marks a state, never carries text, so it is the one colour in the system that is not held to body-text contrast.
- **Bezel Veil** (`rgb(0 0 0 / 0.24)`): the translucent backing behind the on-air legend inside its 1px bezel on the rail — the only transparency token in the system, used so the rail's tone still shows through the badge.
- **Bone** (#e9e5d9): primary engraving — titles, values, key legends.
- **Dim Bone** (#a2a79a): field legends, secondary metadata, band URLs.
- **Faint Bone** (#8d9386): tertiary micro-legends, fader scale, footer machine text. Measured at 4.6:1 on the panel and 5.1:1 on the ground, so it stays legible at 9–11px.
- **Alarm** (#ff6a4d): the audio error line, and nothing else.

### Named Rules
**The One Lamp Rule.** Amber is state, not style. It may appear only where something is genuinely live or focused; two amber elements competing in one viewport means one of them is decoration and must go. The page never uses amber for a heading, an icon, a card edge, or emphasis in prose.

**The Engraved Wood Rule.** There are three text colours and no fourth: bone for what you read first, dim for what labels it, faint for what is machinery. Nothing is pure white and nothing is grey-blue; every step is tinted from the same warm graphite.

**The Token Layer Rule.** Every colour the page paints with — including the mechanical shades a listener never names (`--lamp-off`, `--lamp-bezel`, `--bevel`, `--bevel-press`, `--slot`, `--ident-ink`, `--veil`) — is a `:root` custom property. No colour literal lives in a rule body; the sole exception is the `theme-color` meta tag, which cannot reference a custom property. Translucency is a token too: if a surface needs to let the rail show through, it takes `--veil`, not a new `rgba()`.

## Typography

**Display Font:** Archivo (variable, 400–700, served same-origin from the binary as `/archivo.woff2`, `font-display: swap`, with `ui-sans-serif, system-ui, -apple-system, 'Segoe UI'` behind it)
**Body Font:** Archivo, same stack
**Label/Mono Font:** the platform mono stack (`ui-monospace, 'SFMono-Regular', Menlo, Consolas`) for stream URLs and the footer build line only

**Character:** One humanist-grotesque variable face carries the whole front panel — heavy and tight when it is a track title, small, wide-tracked and uppercase when it is a field legend. The system mono appears exactly twice, where a string is a machine fact a listener will copy (a stream URL) or a machine fact the operator will read (public URL and version). Mono is never used as a texture.

### Hierarchy
- **Display** (700, `clamp(1.6rem, 4.6vw, 3.75rem)`, 1.02, −0.025em, `text-wrap: balance`, max 26ch): the track title. It is the only element on the page allowed above 1rem, and it is capped inside the readout bay, never full-bleed.
- **Display Long** (700, `clamp(1.4rem, 3.1vw, 2.35rem)`, 1.08, −0.015em): applied by script when the title exceeds 32 characters, so a long title steps down rather than turning the panel into a wall of type.
- **Display Compact** (700, `clamp(1.5rem, 7.4vw, 2rem)`, 1.02): one step with two uses — the phone title at ≤420px, which keeps the Display's −0.025em tracking, and the empty-readout `Awaiting track` placeholder, which takes 0.01em because it is a condition, not a name.
- **Title** (600, 0.875rem, 0.04em): station name on the model line, band names in the table, listener and bitrate values in the rail.
- **Body** (400, 0.9375rem, 1.5): artist/album on the readout, station description, no-JS hint. Measures are clamped at 62ch (readout metadata) and 58ch (station description, one ellipsised line on the model line, its own full-width line ≤720px) because the bay is a gauge face, not a column of prose.
- **Label** (600, 0.6875rem, 0.18em, uppercase): the silkscreen field legend. `Air time`, `Listeners`, `Station`, `Now Playing`, `Bands`, `Volume`, `Copy`.
- **Micro** (600, 0.5625rem, 0.16em, uppercase): band table column heads, codec tags, fader scale ticks.
- **Legend Key** (700, 0.8125rem, 0.2em, uppercase): the transport key's word, `Play` / `Pause`.
- **Measure** (600, 1rem, 0.02em, tabular numerals, line-height 1): the air-time odometer inside its window. All counts, durations, bitrates, and buffer sizes carry `font-variant-numeric: tabular-nums` so digits do not jitter as they advance.

### Named Rules
**The Engraved Legend Rule.** A legend is a field name, not a headline: uppercase, 600, 0.16–0.22em tracking, never larger than 0.9375rem, always in the same visual row as the value it names or in a rail strip above a whole bay. A legend never introduces a paragraph and never sits above a heading as an eyebrow.

**The Two Faces Rule.** Archivo for everything a listener reads; the system mono only for URLs and the build line. No second display face, no icon font, no glyph standing in for a drawn mark.

**The Step-Down Rule.** Copy never overflows its gauge: the title steps down one ramp step past 32 characters, the station description ellipsises on one line, and band URLs ellipsise rather than wrap. Nothing on this panel scrolls sideways.

## Layout

The fascia is one column, `max-width: 1120px`, centred on the ground, with 1px hairline edges left and right, stacked as: **rail** (emblem, wordmark, on-air lamp, air-time odometer, listener meter) → **model line** (station name, genre, description) → **stage** (monitor bay + readout bay) → **bands** (header strip, column head, one row per stream) → **footer** (endpoint links, public URL, version).

The stage is a two-column grid — `clamp(140px, 32vw, 360px)` for the square monitor, `minmax(0, 1fr)` for the readout — with the bays separated by a 1px groove and a 1px sheen on each side, not by a gap. The readout bay is a flex column so the transport sits on the bay floor (`margin-top: auto`) and the tuned line pins under it.

Spacing rhythm is measured in bays, not in a scale: `--pad: 24px` horizontally on every bay (16px below 720px); a bay's own vertical padding is 13px for the rail, 11px for a band row, 10px for the model line, 7px for a header strip; the readout body breathes at `clamp(16px, 2.2vw, 26px)` top and `clamp(14px, 1.8vw, 20px)` bottom. Gaps inside a group are 9–11px; gaps between groups in the same bay are 14–28px (`clamp(14px, 2vw, 28px)` between the transport key and the fader). Bay seams are 0px — the groove does the separating.

Band table columns are fixed so the numbers form vertical gauges: band 190px, rate 84px, listeners 104px, buffer 84px, stream URL flexes, copy key 84px.

### Responsive
- **≤900px:** the column head is dropped and each band row wraps: the band key goes full width, rate/listeners/buffer become content-width, the URL takes a full row (`order: 6`), and the copy key shrinks to its text (`padding: 7px 12px`). The per-row "listening" unit is revealed below this breakpoint and hidden above it, because only one of the two places has room.
- **≤720px:** `--pad` drops to 16px, the rail tightens (11px padding, 12px gap) and drops its left border, the listener meter survives at a smaller pitch — 2×9px segments with the last four hidden (`:nth-child(n+9)`), so the gauge still fits one line beside the count — the station description moves to its own second engraved line (`flex: 1 1 100%`, full width) while the second model-line dot stays hidden, the bay header stacks to two lines, the stage collapses to one column, and the monitor goes full width above the readout — still square, capped at `min(100%, 46vh)` and centred, so it keeps dominance without pushing the transport off-screen. The transport key narrows to 118px and the fader's basis to 124px. The bands note is hidden.
- **≤420px:** wordmark tracking relaxes to 0.16em, the listeners legend is hidden (the count and unit remain), the track title drops to the Display Compact step (`clamp(1.5rem, 7.4vw, 2rem)`), and the `No artwork` plate inside the well is hidden.

### Named Rules
**The Groove Rule.** Bays are separated by a 1px `--groove` line with a 1px sheen below it, never by a gap, a gutter, or a card edge. Every band in the fascia is full-bleed; the page has no floating panels and no rounded containers.

**The Square Monitor Rule.** The well is always 1:1 and always recessed. It never becomes a wide banner, a circle, or a background image; below 720px it is capped by viewport height (46vh) rather than by width, so the readout above the fold survives.

## Elevation & Depth

There are no outer shadows in this system. Depth is carved rather than cast: recesses take inset shadows, raised strips take a 1px sheen on their top edge, and every other boundary is a 1px hairline. A key reads as a physical key because of a 2px bottom bevel that collapses when pressed, not because it lifts off the page. Consequently nothing on the panel needs a blur radius larger than 16px, and no element can be mistaken for floating over a background it does not share.

### Shadow Vocabulary
- **Well recess** (`inset 0 0 0 1px var(--edge), inset 0 3px 16px rgb(0 0 0 / 0.65)`): the monitor well. The 1px line is the machined rim; the 3px/16px inset is the depth.
- **Window recess** (`inset 0 1px 3px rgb(0 0 0 / 0.65), inset 0 0 0 1px var(--edge)`): the odometer window — tighter than the well because it is a small gauge.
- **Top sheen** (`inset 0 1px 0 var(--sheen)`): the light catching the upper edge of a raised strip — rail, bay header, key face, tuned line, footer.
- **Under-groove sheen** (`0 1px 0 var(--sheen)`): the catch-light directly below a groove, which is what makes the separator read as a cut rather than a drawn line.
- **Bay seam sheen** (`inset -1px 0 0 var(--sheen)`, `inset 1px 0 0 var(--sheen)`): the two sides of the monitor/readout seam.
- **Lamp bezel** (`inset 0 0 0 1px rgb(0 0 0 / 0.5)` at rest, `inset 0 0 0 1px var(--lamp-bezel)` when lit): a 7px lamp is lit by its own fill and a dark bezel. There is no glow. The socket it sits in is `var(--lamp-off)`, never a dimmed amber.
- **Segment bezel** (`inset 0 0 0 1px var(--slot)`, lit: `inset 0 0 0 1px var(--amber-deep)`): each listener segment is a punched slot; empty is a socket, not a grey bar.

### Named Rules
**The Bezel Rule.** Declare depth once: a recess gets inset shadows, a raised strip gets one sheen line, everything else gets a 1px hairline. Never a border plus a soft outer shadow on the same element.

**The No Halo Rule.** No coloured glow, no `box-shadow` bloom, no gradient behind a lit element. A lamp is a 7px dot in a bezel; the amber it turns is the whole signal.

## Shapes

Form language is machined rectangular. Corners are 3px on keys and 1px on the fader thumb; the fascia, wells, bands, headers, and separators are square (0). The only circles are the 7px lamps and the 3px model-line dots. Nothing is a pill.

Borders are 1px everywhere, and the single 2px line in the system is a key's bottom bevel (`var(--bevel)` at rest, `var(--bevel-press)` under the amber fill, collapsing to 1px and shifting the key down 1px when pressed) — that is the physical push, not a decoration. Grooves are darker than the metal and always paired with a sheen; hairlines (`--edge`) and mouldings (`--edge-hi`) are lighter than the metal. Every mechanical shade is a token: `--lamp-off`, `--lamp-bezel`, `--bevel`, `--bevel-press`, `--slot`, `--ident-ink`.

Links are underlined with a border rather than a text underline: a stream URL or footer link carries a 1px `--edge-hi` bottom border with 1px padding beneath it, which turns amber-deep while the text turns amber on hover (`text-decoration` is `none` everywhere).

The product mark — an antenna mast with two radiating arcs — is authored linework drawn on a 40×34 viewBox: 1.5 stroke on the arcs, 1.2 on the mast, 1.4 on the base, 1.0 on the rungs, 0.62 on the ident inside the well. It appears twice: as the rail emblem and as the no-artwork ident, where the two arcs are duplicated as `arc-pulse` strokes so the ident can emit.

### Named Rules
**The Bevel Rule.** Every control is a rectangle with a 3px radius and a 2px bottom border. Pressing collapses the border to 1px and moves the key down 1px. No pills, no fully rounded buttons, no 12px card radii.

**The Hairline Rule.** 1px is the only border weight a surface may have; 2px exists solely as a key's bevel.

## Components

### Masthead Rail
The unit's top edge: a `--rail` strip with a top sheen, holding the emitter mark, the `Funkstrom` wordmark (0.9375rem, 700, 0.22em uppercase), an on-air badge (a 7px lamp on a `--lamp-off` socket, inside a 1px `--edge-hi` box backed by the `--veil` translucency, legend `On Air` / `Off Air`), a flexible spacer, then a readout group with a left hairline: `Air time` and its odometer window, `Listeners` and its segment meter plus count. Gap 22px, padding `13px var(--pad)`, wraps rather than compresses.

### Odometer Window
`--well` background, `inset 0 1px 3px rgb(0 0 0 / 0.65)` and a 1px `--edge` rim, 3px radius 0, `4px 7px 3px` padding, bone 1rem 600 tabular digits, `H:MM:SS`. It rolls 260ms (translateY 38%→0, opacity 0.35→1) only when a minute turns; seconds advance without motion.

### Listener Meter
Up to twelve slots, 2px apart, unlit as a `--slot` punched bezel and lit with amber fill inside an amber-deep bezel; one slot per listener, capped at twelve, 0.25s ease-out transition. At rest a segment is 3×10px; at ≤720px the pitch tightens to 2×9px and only the first eight slots are shown (`:nth-child(n+9)` is hidden), so the gauge keeps its engraved segments on a phone instead of collapsing into a bare number.

### Monitor Well
A square recessed picture well: `--well` with a 1px `--edge` rim and `inset 0 3px 16px rgb(0 0 0 / 0.65)`, 0 padding, `overflow: hidden`, sitting in its own bay with `clamp(14px, 2.2vw, 26px)` padding. The artwork fills it `object-fit: cover`. The no-artwork ident (aria-hidden) is the same mark at 76% width in `--ident-ink`, with the 0.6875rem `No artwork` plate (label size, 0.14em, faint bone) at `10px / 8px` in the corner. While the stream is received, a `::after` overlay carries a 1px `--amber-deep` border on a 0.25s ease-out transition — it rides above the artwork, which would otherwise hide an inset shadow.

### Bay Header Strip
The furniture above each bay: `--rail` fill, 1px `--groove` bottom border, a 1px sheen below it, `7px var(--pad)` padding, `min-height: 34px`, a `--label` on the left and a `--state` on the right (0.6875rem 600 0.16em uppercase, amber, `aria-live="polite"`; it renders empty and collapses when there is no state). States in use: `Connecting`, `Buffering`, and empty for steady play.

### Readout Body
Flex column, 10px gap, top `clamp(16px, 2.2vw, 26px)` padding. The `h1` carries the Display ramp with `text-wrap: balance` and `overflow-wrap: anywhere`; when the endpoint has no track it renders `Awaiting track` through `:empty::before` at the Display Compact step with 0.01em tracking in faint bone, so the bay states the condition instead of collapsing. Artist and album share one `--bone-dim` line with a `·` separator that rides with the album (`#trackArtist:not(:empty) ~ #trackAlbum:not(:empty)::before`), so a wrapped line opens with the dot instead of stranding it. Errors print in `--alarm` at 0.8125rem.

### Transport Key
A rectangular key: `--rail` face, 1px `--edge-hi` border, 2px `--bevel` bottom bevel, 3px radius, `13px 22px 11px`, `min-width: 136px`, `min-height: 50px`, top sheen. Contents: a 7px lamp on a `--lamp-off` socket, then the legend (`Play` / `Pause`, 0.8125rem 700 0.2em uppercase, bone). Hover raises only the border to `--bone-faint`; active shifts the key 1px and halves the bevel. Pressed (`aria-pressed="true"`, which is what drives the whole page's `is-playing` state): amber face, amber-deep border, `--bevel-press` bevel, legend and lamp in `--well`. Transitions: background and border 0.18s ease-out, transform 0.09s ease-out.

### Volume Fader
A native range input, re-skinned: 32px tall, 4px track in `--edge` filled amber to the current value via a two-stop gradient driven by `--fill` (Firefox uses `::-moz-range-progress` instead), 9×20px bone thumb with a 1px `#0c0f0d` border and 1px radius. Head row holds a `Volume` legend and the numeric value (0.8125rem 600 tabular, dim). Under the track, a 3-tick scale `0 · 50 · 100` at 0.5625rem 0.12em in faint bone. Focus ring offsets to 6px so it clears the thumb.

### Band Table
A column head strip (micro legends, `--rail`) and one row per stream: 1px `--edge` bottom border, 11px vertical padding. Each row holds a **band key** (same bevel as the transport key, with a lamp, the band name and a codec tag at 0.5625rem), the rate with a `kbps` unit, the listener count with a `listening` unit, a buffer cell, the mono stream URL, and a **copy key**. An active band key takes an amber-deep border and `rgb(255 176 32 / 0.09)` wash, with the name in amber. When the encoder is asleep the buffer cell stops reporting stale bytes and states `Idle` or `Offline` instead, at 0.6875rem 0.14em uppercase in faint bone.

### Copy Key
Outlined at rest (1px `--edge-hi`, transparent fill, 3px radius, `--label` type in dim bone, 84px wide). Hover brightens text to bone and border to bone-faint; after a copy it reads `Copied` in amber with an amber-deep border for two seconds.

### Stream URL / Footer Link
Mono 0.75rem in dim bone with a 1px `--edge-hi` bottom border and 1px bottom padding; hover lifts text to bone (URL) or amber (footer link) and the border to amber-deep. No `text-decoration`.

### Tuned Line
Pinned under the readout bay by `margin-top: auto`: `9px var(--pad) 11px`, 1px `--groove` top border with a sheen, micro uppercase 0.16em in faint bone, with the stream name and bitrate in `--bone-dim` 600.

### Footer
`18px var(--pad) 22px`, 1px `--groove` top border with sheen, space-between on baseline: endpoint links (`Status`, `Track`, `API`) as footer links, and the public URL plus version in mono 0.6875rem faint bone.

### No-JS Fallback
A `<noscript>` style block removes the transport, the state line, the bands note, every band key and copy key, and the column head's link column; it reveals `band-plain` (the band name as a plate with its codec) and the hint "Playback needs JavaScript. Open any stream URL below in a player." The stream URLs remain real links, so the page still tunes a device without scripts.

### Browser Surfaces
`::selection` is amber on well. `caret-color` is amber. The scrollbar is 10px with a `--edge` thumb, 2px ground border, 0 radius, hover `--edge-hi`, track ground (Firefox: `scrollbar-color: var(--edge-hi) var(--ground)`, thin, `color-scheme: dark`). Focus is `2px solid var(--amber)` at `2px` offset on every focusable thing.

## Do's and Don'ts

### Do:
- **Do** separate bays with a 1px `--groove` line and a 1px sheen beneath it; keep every band full-bleed.
- **Do** give every field a silkscreen legend in the same row as its value, uppercase at 0.16–0.22em, no larger than 0.9375rem.
- **Do** keep amber for live or focused state only, and check that only one amber claim competes in a viewport.
- **Do** use `font-variant-numeric: tabular-nums` on every count, rate, duration, and buffer size.
- **Do** build controls as 3px-radius rectangles with a 2px bottom bevel that collapses on press.
- **Do** state machine conditions in words (`Awaiting track`, `Buffering`, `Idle`, `Offline`) instead of showing a blank or a stale value.
- **Do** take every colour from the `:root` token layer, including mechanical shades and the `--veil` translucency; the only colour literal allowed outside it is the unmatchable `theme-color` meta.
- **Do** theme selection, caret, scrollbar, focus ring, link underline, and tabular numerals from the palette in any new surface.

### Don't:
- **Don't** add cards, floating panels, glass, blur, or any outer `box-shadow`; depth is inset or absent.
- **Don't** use amber for headings, icons, prose emphasis, or as a background wash larger than a pressed key.
- **Don't** add a coloured glow, halo, or gradient bloom behind a lamp, key, or well.
- **Don't** introduce a second typeface, an icon font, an emoji, or a Unicode glyph standing in for the drawn mark.
- **Don't** use pills, fully rounded buttons, or corners above 3px on controls.
- **Don't** put a coloured `border-left` accent on a row, band, or callout; state is carried by the key's border and lamp.
- **Don't** use gradient text, or mono type for anything other than URLs and build facts.
