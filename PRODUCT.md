# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

People on the home network, in the evening, on a phone or laptop, who want music to start in one tap. Secondary: the same household grabbing a stream URL for VLC, a phone app, or a kitchen speaker; and the operator who runs the server and reads its facts.

## Product Purpose

Turn a folder of audio files on a personal machine into a continuous radio broadcast that any player can tune into. The web page is the station's front door: what is on air now, how to listen, and what the server is doing.

## Positioning

All-in-one broadcast server: it scans the library, builds the playlist, transcode-encodes with FFmpeg, and fans the encoded stream out to unlimited listeners behind Icecast-compatible headers, while the wall-clock timeline keeps advancing and FFmpeg sleeps when nobody listens. Every listener hears the same broadcast at the same second, in any of the configured formats, without a source client.

## Operating Context

- Browser on the LAN at home, usually in dim rooms in the evening, often on a phone held in one hand.
- The same broadcast is also consumed outside the browser through the Icecast endpoints (VLC, mpv, phone radio apps, hardware players), so stream URLs must stay copyable and legible.
- The server may run on a Raspberry Pi or small VPS: idle CPU is zero by design, and the page must not undermine that (no polling that wakes a sleeping transcode, no heavy assets).
- Everything is served from the binary: no internet, no CDN, no build step at runtime.
- Machine-readable neighbours: `/status`, `/current`, `/cover.jpg`, `/docs` (OpenAPI). The page surfaces and links them.

## Capabilities and Constraints

- Live data available to the page: station name, genre, description; uptime; one entry per configured stream (name, bitrate, format/MIME, live listener count); total listeners; now-playing title, artist, album; cover art per track (may be absent).
- Transport is browser-native audio: play/pause, volume, stream switching, copy-URL, keyboard control, `/status` and `/current` polling every 8s, paused while the tab is hidden, no-JavaScript fallback.
- Single embedded HTML document (`templates/info.html`, `include_str!`), inline CSS/JS, string-replacement templating, no third-party requests. Any font, icon, or image ships inside the binary and is served from the same origin.
- Served HTML must keep the literal strings `Funkstrom` and `Now Playing` (asserted by `e2e/test.sh`).
- Accessibility already in place and must survive: focus-visible rings, `aria-live` for player state, `aria-pressed` on stream keys, reduced-motion support, keyboard play/pause.

## Brand Commitments

- The page speaks as **Funkstrom**, not as the operator's private station brand (confirmed): the product identity is the constant, while station name, genre, description, track, and art are content slots that differ per instance.
- Existing product mark: an antenna mast radiating two arcs, drawn in the product's cyan on deep navy (`favicon.ico`, `.github/readme/banner.svg`). The mast-and-arcs silhouette is the recognizable trait to preserve.
- Voice: terse, factual, technical, no marketing language, no hype, no invented claims. Server facts are stated plainly; errors name the problem and the recovery.

## Evidence on Hand

- Live endpoints verifiable against a running instance: `/status`, `/current`, `/cover.jpg`, `/docs`.
- Real data captured from a running station (128 mp3 / 320 mp3 / 160 ogg, uptime, per-stream listeners): usable as demonstration content.
- The bundled test library (`test_music/song-{1,2,3}.mp3`) has **no embedded artwork**, so the no-art state is a normal state, not an edge case; artwork must never be assumed.
- No customer quotes, benchmarks, pricing, or press exist. None may be fabricated.

## Product Principles

1. Tune in within one tap; everything else is secondary to that.
2. Show the machine honestly: every number on the page comes from a real endpoint.
3. The page is the product's face on a home network in the evening: readable across a dim room, quiet when idle, never decorative noise.
4. Radically small surface: one document, no third-party requests, no idle work.
5. Any format, any player, one broadcast: the Icecast endpoints stay first-class citizens, not footnotes.

## Accessibility & Inclusion

Dark-surface readability in dim rooms with body text ≥4.5:1 and large text ≥3:1; touch targets sized for one-handed phone use; keyboard operation for every control; visible focus; `prefers-reduced-motion` respected; state conveyed by text and shape, not colour alone.
