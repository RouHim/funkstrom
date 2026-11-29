# Surface: station front page (`/`)

Scope: `templates/info.html` — the single server-rendered listener page, embedded via `include_str!`.
Visitor mode: **Experience**. The broadcast is the artifact; the page recedes behind station state.
Audience: household LAN listeners, evening, phone in one hand. Secondary: anyone copying a stream URL.
Action: hear music within one tap; understand what is on air and what the machine is doing.
Constraints: one embedded document, no external requests, no CDN, offline; `Funkstrom` and `Now Playing`
must remain literal in the served HTML (`e2e/test.sh`); all existing transport behaviour preserved.

seed: none (unavailable — installed impeccable 4.8.0 ships no `concept-seed`; direction derived and picked by the user)

## Direction contract

THESIS: the page is the front panel of the transmitter you own — one machined fascia, bone engraving, a
single amber signal lamp. It refuses the category's album-art card on a dark gradient above a floating
glass player bar, which is exactly the page being replaced.

OWN-WORLD: anodised graphite-green ground `#161917`, panel `#1B1F1C`, rail strip `#222723`, recessed wells
`#0E1110` with machined grooves `#0C0F0D`, bone silkscreen `#E9E5D9`, dim engraving `#A2A79A`, faint
`#8D9386`, hairlines `#2E342F`, one amber signal `#FFB020` and its press `#B26E06`, alarm `#FF6A4D`;
1px hairlines and grooves instead of cards; engraved uppercase labels at +0.16–0.18em, tabular numerals,
keys rectangular with a 2px bottom bevel, never pills; the antenna-mast-and-arcs mark drawn as linework
and set both in the rail and as the no-artwork ident in the monitor well.

STORY: this machine is on air; here is what it is playing; here is how you listen; here is what it is
doing. No marketing, no claims the endpoints cannot back.

FIRST VIEWPORT: masthead rail (emblem, Funkstrom wordmark, ON AIR lamp, air-time odometer, listener
meter), a thin model line carrying station name, genre and description, then the stage: a square
recessed monitor well holding the track's artwork or the emitter ident, beside it the now-playing
readout at up to 3.75rem with the amber transport key and engraved volume fader on the bay floor, and
the tuned strip under both. Below 720px the monitor goes full width on a 16:9 crop above the readout.

FORM: instrument fascia; one dominant move — the lit monitor well with the amber transport — everything
else engraved and quiet. The well and the masthead share one hairline grid.

SIGNATURE: while the stream is being received the monitor's frame carries the amber signal, the
emitter's arcs pulse outward on a 3.2s cycle (no-artwork state), and the transport key holds its amber
fill; the air-time odometer advances locally every second and rolls when a minute turns; the listener
meter fills one engraved segment per listener on the rail.

Unresolved: none — full design rework authorised by the user ("full rework allowed"); behaviour and
endpoints stay.
