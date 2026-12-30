## [1.8.12](https://github.com/RouHim/funkstrom/compare/1.8.11...1.8.12) (2026-12-30)

## [1.8.11](https://github.com/RouHim/funkstrom/compare/1.8.10...1.8.11) (2026-12-28)

## [1.8.10](https://github.com/RouHim/funkstrom/compare/1.8.9...1.8.10) (2026-12-27)

## [1.8.9](https://github.com/RouHim/funkstrom/compare/1.8.8...1.8.9) (2026-12-19)

## [1.8.8](https://github.com/RouHim/funkstrom/compare/1.8.7...1.8.8) (2026-12-18)

## [1.8.7](https://github.com/RouHim/funkstrom/compare/1.8.6...1.8.7) (2026-12-17)

## [1.8.6](https://github.com/RouHim/funkstrom/compare/1.8.5...1.8.6) (2026-12-16)

## [1.8.5](https://github.com/RouHim/funkstrom/compare/1.8.4...1.8.5) (2026-12-15)

### Bug Fixes

* **stream:** serve ICY metadata for Opus and Ogg ([0390b84](https://github.com/RouHim/funkstrom/commit/0390b8405207fa8bf1c09d8a09ea93f4b2493319))

## [1.8.4](https://github.com/RouHim/funkstrom/compare/1.8.3...1.8.4) (2026-12-14)

### Bug Fixes

* **stream:** start new listeners after the last encoder discontinuity ([408370c](https://github.com/RouHim/funkstrom/commit/408370c2a1dc9eabbddad7e21b3aaa3e5dc40e7c))

## [1.8.3](https://github.com/RouHim/funkstrom/compare/1.8.2...1.8.3) (2026-12-13)

## [1.8.2](https://github.com/RouHim/funkstrom/compare/1.8.1...1.8.2) (2026-12-08)

### Bug Fixes

* **stream:** discard a killed encoder's partial page at the run boundary ([b9698c2](https://github.com/RouHim/funkstrom/commit/b9698c2ddc65d3337b7bd84cfac54c388ea396b7))
* **stream:** keep Ogg streams one logical stream across tracks ([d436463](https://github.com/RouHim/funkstrom/commit/d436463553a3cf4518f4b805e917fe4e7ce11a71))

## [1.8.1](https://github.com/RouHim/funkstrom/compare/1.8.0...1.8.1) (2026-12-05)

# [1.8.0](https://github.com/RouHim/funkstrom/compare/1.7.4...1.8.0) (2026-12-04)

### Bug Fixes

* **scanner:** clear committed batches and configure WAL before the pool ([8157cd8](https://github.com/RouHim/funkstrom/commit/8157cd89855b22a0fb2455fcf425a6496df98992))
* **stream:** close the Ogg encoder cleanly at every track change ([2a85cdc](https://github.com/RouHim/funkstrom/commit/2a85cdc101c61aa2aa02be198844edf5e1b2af23))
* **stream:** harden encoder stop and track-wrap detection ([8ab0b5f](https://github.com/RouHim/funkstrom/commit/8ab0b5f3a7ad9f6bc81f57cf4aba305a1ebd13f4))

### Features

* **scanner:** harden and parallelize library scanning ([c87dada](https://github.com/RouHim/funkstrom/commit/c87dada00c1fc36d1d7efc3206ee1423d6d06bac))

## [1.7.4](https://github.com/RouHim/funkstrom/compare/1.7.3...1.7.4) (2026-11-30)

### Bug Fixes

* **stream:** replay the Ogg header to late listeners ([50a9060](https://github.com/RouHim/funkstrom/commit/50a9060b4376d5fde2c541041882516acf227be2))

## [1.7.3](https://github.com/RouHim/funkstrom/compare/1.7.2...1.7.3) (2026-11-30)

### Bug Fixes

* **ci:** merge duplicate checkout with-block that made the workflow invalid ([a5a85fc](https://github.com/RouHim/funkstrom/commit/a5a85fc925ee4cf4a977683690df579a4872bbe1))
* **deps:** patch two RUSTSEC vulnerabilities and two unsound transitive crates ([e9c8f36](https://github.com/RouHim/funkstrom/commit/e9c8f36ce643b87310f42521ba43fdbd0d8f162c))
* **stream:** replay the Ogg header to late listeners ([030cf3d](https://github.com/RouHim/funkstrom/commit/030cf3d64bb37b5923b62c7ef04fbf3c744e503b))

### Reverts

* **stream:** drop unreviewed Ogg header prologue feature ([484ab0e](https://github.com/RouHim/funkstrom/commit/484ab0e9c2ac6e52f83747055143b4be4162782e))

## [1.7.2](https://github.com/RouHim/funkstrom/compare/1.7.1...1.7.2) (2026-11-30)

### Bug Fixes

* **security:** close XSS, stalled-listener memory growth and path leak ([3a3a578](https://github.com/RouHim/funkstrom/commit/3a3a578f4b39678d2d3af6e1cc7bf1bcba23d9c8))

## [1.7.1](https://github.com/RouHim/funkstrom/compare/1.7.0...1.7.1) (2026-11-30)

### Bug Fixes

* **stream:** count listeners per stream ([3fc5efc](https://github.com/RouHim/funkstrom/commit/3fc5efc524104c9ac6c7aa35f767034f59864436))

# [1.7.0](https://github.com/RouHim/funkstrom/compare/1.6.29...1.7.0) (2026-11-29)

### Bug Fixes

* **config:** keep stream order stable across restarts ([c999331](https://github.com/RouHim/funkstrom/commit/c999331d08dde151464b13d01dec8e143c185dab))
* **ui:** close the critic's findings on the station page ([88a7d7b](https://github.com/RouHim/funkstrom/commit/88a7d7b9c5275634a0f015f71395278ac481e786))

### Features

* **ui:** rebuild the listener page as a transmitter fascia ([8bebb71](https://github.com/RouHim/funkstrom/commit/8bebb71f7260d1e55ad3bf9c3eb8e0b81708c57e))
* **ui:** set the API docs into the fascia ([9f89e0b](https://github.com/RouHim/funkstrom/commit/9f89e0b0a44fcbb619ba280ae6d1a3805b2d44ea))

## [1.6.29](https://github.com/RouHim/funkstrom/compare/1.6.28...1.6.29) (2026-11-28)

## [1.6.28](https://github.com/RouHim/funkstrom/compare/1.6.27...1.6.28) (2026-11-28)

## [1.6.27](https://github.com/RouHim/funkstrom/compare/1.6.26...1.6.27) (2026-11-25)

## [1.6.26](https://github.com/RouHim/funkstrom/compare/1.6.25...1.6.26) (2026-11-25)

## [1.6.25](https://github.com/RouHim/funkstrom/compare/1.6.24...1.6.25) (2026-11-21)

## [1.6.24](https://github.com/RouHim/funkstrom/compare/1.6.23...1.6.24) (2026-11-20)

## [1.6.23](https://github.com/RouHim/funkstrom/compare/1.6.22...1.6.23) (2026-11-15)

## [1.6.22](https://github.com/RouHim/funkstrom/compare/1.6.21...1.6.22) (2026-11-13)

## [1.6.21](https://github.com/RouHim/funkstrom/compare/1.6.20...1.6.21) (2026-11-11)

## [1.6.20](https://github.com/RouHim/funkstrom/compare/1.6.19...1.6.20) (2026-11-10)

## [1.6.19](https://github.com/RouHim/funkstrom/compare/1.6.18...1.6.19) (2026-11-07)

## [1.6.18](https://github.com/RouHim/funkstrom/compare/1.6.17...1.6.18) (2026-10-29)

## [1.6.17](https://github.com/RouHim/funkstrom/compare/1.6.16...1.6.17) (2026-10-28)

## [1.6.16](https://github.com/RouHim/funkstrom/compare/1.6.15...1.6.16) (2026-10-28)

## [1.6.15](https://github.com/RouHim/funkstrom/compare/1.6.14...1.6.15) (2026-10-21)

## [1.6.14](https://github.com/RouHim/funkstrom/compare/1.6.13...1.6.14) (2026-10-18)

## [1.6.13](https://github.com/RouHim/funkstrom/compare/1.6.12...1.6.13) (2026-10-18)

## [1.6.12](https://github.com/RouHim/funkstrom/compare/1.6.11...1.6.12) (2026-10-16)

## [1.6.11](https://github.com/RouHim/funkstrom/compare/1.6.10...1.6.11) (2026-10-15)

## [1.6.10](https://github.com/RouHim/funkstrom/compare/1.6.9...1.6.10) (2026-10-10)

## [1.6.9](https://github.com/RouHim/funkstrom/compare/1.6.8...1.6.9) (2026-09-29)

## [1.6.8](https://github.com/RouHim/funkstrom/compare/1.6.7...1.6.8) (2026-09-20)

## [1.6.7](https://github.com/RouHim/funkstrom/compare/1.6.6...1.6.7) (2026-09-18)

## [1.6.6](https://github.com/RouHim/funkstrom/compare/1.6.5...1.6.6) (2026-09-13)

## [1.6.5](https://github.com/RouHim/funkstrom/compare/1.6.4...1.6.5) (2026-09-13)

## [1.6.4](https://github.com/RouHim/funkstrom/compare/1.6.3...1.6.4) (2026-09-10)

## [1.6.3](https://github.com/RouHim/funkstrom/compare/1.6.2...1.6.3) (2026-08-29)

## [1.6.2](https://github.com/RouHim/funkstrom/compare/1.6.1...1.6.2) (2026-08-24)

## [1.6.1](https://github.com/RouHim/funkstrom/compare/1.6.0...1.6.1) (2026-08-24)

# [1.6.0](https://github.com/RouHim/funkstrom/compare/1.5.6...1.6.0) (2026-08-24)


### Bug Fixes

* address code-review findings for Swagger vendoring ([26eeb3b](https://github.com/RouHim/funkstrom/commit/26eeb3b36309ec88b0a363cee8538bbcf52f87e9))


### Features

* embed Swagger UI assets offline, document /cover.jpg in OpenAPI spec ([071034f](https://github.com/RouHim/funkstrom/commit/071034f9aac21d6dcd766dfad35da5bf061fe525))

## [1.5.6](https://github.com/RouHim/funkstrom/compare/1.5.5...1.5.6) (2026-08-24)


### Bug Fixes

* gate info_page_context_with_streams test helper behind cfg(test) ([e354135](https://github.com/RouHim/funkstrom/commit/e35413597d13dad364f5f2a30119ac2872278c44))

## [1.5.5](https://github.com/RouHim/funkstrom/compare/1.5.4...1.5.5) (2026-08-18)

## [1.5.4](https://github.com/RouHim/funkstrom/compare/1.5.3...1.5.4) (2026-08-16)

## [1.5.3](https://github.com/RouHim/funkstrom/compare/1.5.2...1.5.3) (2026-08-05)

## [1.5.2](https://github.com/RouHim/funkstrom/compare/1.5.1...1.5.2) (2026-08-04)

## [1.5.1](https://github.com/RouHim/funkstrom/compare/1.5.0...1.5.1) (2026-07-30)


### Bug Fixes

* add favicon.ico to Containerfile COPY for Docker builds ([c95a50a](https://github.com/RouHim/funkstrom/commit/c95a50a26f25432e1931b5588d91bfe929c7593c))

# [1.5.0](https://github.com/RouHim/funkstrom/compare/1.4.36...1.5.0) (2026-07-30)


### Bug Fixes

* cargo fmt ([13a563d](https://github.com/RouHim/funkstrom/commit/13a563d7d0e0cd55250069fb6239c5fe5fec199a))


### Features

* replace logo/banner with IconKitchen broadcast tower icon, add favicon route ([de4270a](https://github.com/RouHim/funkstrom/commit/de4270a120bb44bacb5b0776ca859d48dbc823d3))

## [1.4.36](https://github.com/RouHim/funkstrom/compare/1.4.35...1.4.36) (2026-07-27)

## [1.4.35](https://github.com/RouHim/funkstrom/compare/1.4.34...1.4.35) (2026-07-27)

## [1.4.34](https://github.com/RouHim/funkstrom/compare/1.4.33...1.4.34) (2026-07-26)

## [1.4.33](https://github.com/RouHim/funkstrom/compare/1.4.32...1.4.33) (2026-07-26)

## [1.4.32](https://github.com/RouHim/funkstrom/compare/1.4.31...1.4.32) (2026-07-25)

## [1.4.31](https://github.com/RouHim/funkstrom/compare/1.4.30...1.4.31) (2026-07-24)

## [1.4.30](https://github.com/RouHim/funkstrom/compare/1.4.29...1.4.30) (2026-07-23)

## [1.4.29](https://github.com/RouHim/funkstrom/compare/1.4.28...1.4.29) (2026-07-21)

## [1.4.28](https://github.com/RouHim/funkstrom/compare/1.4.27...1.4.28) (2026-07-21)

## [1.4.27](https://github.com/RouHim/funkstrom/compare/1.4.26...1.4.27) (2026-07-15)

## [1.4.26](https://github.com/RouHim/funkstrom/compare/1.4.25...1.4.26) (2026-07-13)

## [1.4.25](https://github.com/RouHim/funkstrom/compare/1.4.24...1.4.25) (2026-07-02)

## [1.4.24](https://github.com/RouHim/funkstrom/compare/1.4.23...1.4.24) (2026-06-28)

## [1.4.23](https://github.com/RouHim/funkstrom/compare/1.4.22...1.4.23) (2026-06-25)

## [1.4.22](https://github.com/RouHim/funkstrom/compare/1.4.21...1.4.22) (2026-06-25)

## [1.4.21](https://github.com/RouHim/funkstrom/compare/1.4.20...1.4.21) (2026-06-25)

## [1.4.20](https://github.com/RouHim/funkstrom/compare/1.4.19...1.4.20) (2026-06-21)

## [1.4.19](https://github.com/RouHim/funkstrom/compare/1.4.18...1.4.19) (2026-06-21)

## [1.4.18](https://github.com/RouHim/funkstrom/compare/1.4.17...1.4.18) (2026-06-21)

## [1.4.17](https://github.com/RouHim/funkstrom/compare/1.4.16...1.4.17) (2026-06-20)

## [1.4.16](https://github.com/RouHim/funkstrom/compare/1.4.15...1.4.16) (2026-06-20)

## [1.4.15](https://github.com/RouHim/funkstrom/compare/1.4.14...1.4.15) (2026-06-20)

## [1.4.14](https://github.com/RouHim/funkstrom/compare/1.4.13...1.4.14) (2026-06-19)

## [1.4.13](https://github.com/RouHim/funkstrom/compare/1.4.12...1.4.13) (2026-06-19)

## [1.4.12](https://github.com/RouHim/funkstrom/compare/1.4.11...1.4.12) (2026-06-18)

## [1.4.11](https://github.com/RouHim/funkstrom/compare/1.4.10...1.4.11) (2026-06-18)

## [1.4.10](https://github.com/RouHim/funkstrom/compare/1.4.9...1.4.10) (2026-06-17)

## [1.4.9](https://github.com/RouHim/funkstrom/compare/1.4.8...1.4.9) (2026-06-17)

## [1.4.8](https://github.com/RouHim/funkstrom/compare/1.4.7...1.4.8) (2026-06-16)

## [1.4.7](https://github.com/RouHim/funkstrom/compare/1.4.6...1.4.7) (2026-06-16)

## [1.4.6](https://github.com/RouHim/funkstrom/compare/1.4.5...1.4.6) (2026-06-15)

## [1.4.5](https://github.com/RouHim/funkstrom/compare/1.4.4...1.4.5) (2026-06-15)

## [1.4.4](https://github.com/RouHim/funkstrom/compare/1.4.3...1.4.4) (2026-06-14)

## [1.4.3](https://github.com/RouHim/funkstrom/compare/1.4.2...1.4.3) (2026-06-14)

## [1.4.2](https://github.com/RouHim/funkstrom/compare/1.4.1...1.4.2) (2026-06-09)


### Bug Fixes

* **audio:** prevent idle FFmpeg thrashing after pause ([106533f](https://github.com/RouHim/funkstrom/commit/106533f461707aeca2bcd6c17aecc8385ee5491f))
* **test:** replace spawn_blocking with try_recv loop in idle-detection test ([b0d6acc](https://github.com/RouHim/funkstrom/commit/b0d6acc381ecba5a0cd0b0d6d070bb25544b18c6))

## [1.4.1](https://github.com/RouHim/funkstrom/compare/1.4.0...1.4.1) (2026-06-06)


### Bug Fixes

* **ci:** copy build.rs into container build context ([f745651](https://github.com/RouHim/funkstrom/commit/f745651760cf05f34687f7976d5cdbdaa86eba61))

# [1.4.0](https://github.com/RouHim/funkstrom/compare/1.3.0...1.4.0) (2026-06-06)


### Features

* **audio:** pause FFmpeg when idle for 60s with no listeners ([91577cb](https://github.com/RouHim/funkstrom/commit/91577cb5aa088dd0cba02283e46785eb0c3551dc))

### Bug Fixes

* **audio:** fix idle FFmpeg thrashing where timeline ticks (~100ms) caused immediate restart after pause, defeating idle CPU savings; wrap idle-pause select in inner loop so only listener connect or sender-drop breaks the pause

# [1.3.0](https://github.com/RouHim/funkstrom/compare/1.2.3...1.3.0) (2026-06-06)


### Features

* show build version in web UI ([87f103c](https://github.com/RouHim/funkstrom/commit/87f103c3dc774e15441765f923f955641f2429ec))
* **audio:** pause FFmpeg transcoding when no listeners for 60s to reduce idle CPU to near zero; resume on first listener connect or timeline change

## [1.2.3](https://github.com/RouHim/funkstrom/compare/1.2.2...1.2.3) (2026-06-05)


### Bug Fixes

* replace bind_address with public_url to fix album art StreamUrl ([1415fb4](https://github.com/RouHim/funkstrom/commit/1415fb4a868069858e4110ee1585862448ae47a3))

## [1.2.3](https://github.com/RouHim/funkstrom/compare/1.2.2...1.2.3) (2026-06-05)


### Bug Fixes

* **server:** replace bind_address config with public_url to fix album art StreamUrl containing unroutable 0.0.0.0; add cover.jpg endpoint test coverage and empty track_path guard

## [1.2.2](https://github.com/RouHim/funkstrom/compare/1.2.1...1.2.2) (2026-06-04)
## [1.2.1](https://github.com/RouHim/funkstrom/compare/1.2.0...1.2.1) (2026-06-04)


### Bug Fixes

* remove initial ICY metadata block that misaligned byte counters ([a61ca40](https://github.com/RouHim/funkstrom/commit/a61ca400c29790c35e2095e5ccfbf4e7fa2922fe))

# [1.2.0](https://github.com/RouHim/funkstrom/compare/1.1.2...1.2.0) (2026-06-04)


### Features

* inject ICY metadata into MP3/AAC streams, pass metadata to FFmpeg for OGG/FLAC ([83d3aae](https://github.com/RouHim/funkstrom/commit/83d3aaedec8b1a061d7b7cb3e72afb9049f5710e))

## [1.1.2](https://github.com/RouHim/funkstrom/compare/1.1.1...1.1.2) (2026-06-04)


### Bug Fixes

* add targeted allow(dead_code) for test-only and unused items ([071107a](https://github.com/RouHim/funkstrom/commit/071107a00fbd58ff775aef97301c6d9c457c84e0))
* P1-P3 code review findings ([5fd74b0](https://github.com/RouHim/funkstrom/commit/5fd74b04ee72dd697aa546fd23ecf1c22ab9c93a))

## [1.1.1](https://github.com/RouHim/funkstrom/compare/1.1.0...1.1.1) (2026-06-04)


### Bug Fixes

* **build:** add retry and content validation to container ffmpeg download ([5613eb6](https://github.com/RouHim/funkstrom/commit/5613eb656c101650f7beb6d845d95d6d38c3ef7c))

# [1.1.0](https://github.com/RouHim/funkstrom/compare/1.0.6...1.1.0) (2026-06-04)


### Bug Fixes

* Add timeout to metadata curl requests in sync tests ([57012fb](https://github.com/RouHim/funkstrom/commit/57012fb539b265c2a047de0188550873d5c79bed))
* **audio:** always pass -ss to ffmpeg to prevent mp3 muxer initial buffering delay ([72ff3ed](https://github.com/RouHim/funkstrom/commit/72ff3ede71f71824d7f2ba29b9e4b7e8f560a9f5))
* **audio:** elevate FFmpeg error logging and fix backoff reset ([ac9bc56](https://github.com/RouHim/funkstrom/commit/ac9bc56ad5a6c2b88cbad65a9ab6d94cd5545165)), closes [#2](https://github.com/RouHim/funkstrom/issues/2) [Hi#Quality](https://github.com/Hi/issues/Quality)
* **audio:** make encoding always-on regardless of listener count ([a410e73](https://github.com/RouHim/funkstrom/commit/a410e7359a142718c3f678d2ab46ea486637c290))
* **audio:** prevent tokio thread starvation in multi-stream encoding ([709c6d9](https://github.com/RouHim/funkstrom/commit/709c6d954379a5c82d076220e7e90086920e6fdd))
* **audio:** remove BufReader from FFmpeg stdout to prevent read starvation ([d6d0bbe](https://github.com/RouHim/funkstrom/commit/d6d0bbe1333ee4729a6aaf016159c627a1137677))
* **ci:** remove prime stream endpoint step to fix e2e listener count tests ([c6780ab](https://github.com/RouHim/funkstrom/commit/c6780ab6e3c01d1bb167004bd5962263a3a461db))
* **playback:** remove is_encoding_active gating from timeline ([7dda055](https://github.com/RouHim/funkstrom/commit/7dda05553f97ec5dffd23d8a4b75d2e23f551b62))
* **ui:** prevent stream switching from restarting playback ([53ff62b](https://github.com/RouHim/funkstrom/commit/53ff62b4a3d17888acb0ea32898d9b4f0dd999ee))


### Features

* **audio:** pause FFmpeg when no listeners and wire through pipeline ([88715c7](https://github.com/RouHim/funkstrom/commit/88715c777c47e6658e34cc94f631788c9e3f07e4))
* **buffer:** add FanoutBuffer with per-listener cursors ([3b8f952](https://github.com/RouHim/funkstrom/commit/3b8f95238c02507b1d5c18fa878f60881c555949))
* **main:** wire timeline-driven architecture ([8cb3295](https://github.com/RouHim/funkstrom/commit/8cb32956662b2fb655a9641c3ae030ea4f667558))
* **scanner:** extract track duration via ffprobe ([cbf18bb](https://github.com/RouHim/funkstrom/commit/cbf18bba74e538d33eeaace1faedf7e947d8e0f8))
* **server:** add per-stream listener counting with RAII guard ([14d3ec0](https://github.com/RouHim/funkstrom/commit/14d3ec0897e3f162863667a9a4fed019a624d0db))
* **timeline:** add PlaybackDirector with virtual clock ([546a155](https://github.com/RouHim/funkstrom/commit/546a1551c6867b48000a0ef860495a82bc2b42a6))

## [1.0.6](https://github.com/RouHim/funkstrom/compare/1.0.5...1.0.6) (2026-03-08)


### Bug Fixes

* harden ffmpeg path resolution for container runtime ([58040cd](https://github.com/RouHim/funkstrom/commit/58040cd3723aa927b64515b127abb19c324f2e7e))

## [1.0.5](https://github.com/RouHim/funkstrom/compare/1.0.4...1.0.5) (2026-03-08)


### Bug Fixes

* remove unused url field from StationConfig ([58655b4](https://github.com/RouHim/funkstrom/commit/58655b49d803ddb661245c86a756678543b9704b))

## [1.0.4](https://github.com/RouHim/funkstrom/compare/1.0.3...1.0.4) (2026-03-08)


### Bug Fixes

* **ci:** publish container images to ghcr ([2b49dd0](https://github.com/RouHim/funkstrom/commit/2b49dd0617bf269674c044e29f5d1eb8071d3b67))

## [1.0.3](https://github.com/RouHim/funkstrom/compare/1.0.2...1.0.3) (2026-03-08)


### Bug Fixes

* **ci:** use docker buildx for image publish ([e917daa](https://github.com/RouHim/funkstrom/commit/e917daa595035c48ae627132b3161dc9edd607cf))

## [1.0.2](https://github.com/RouHim/funkstrom/compare/1.0.1...1.0.2) (2026-03-08)


### Bug Fixes

* **ci:** make container publish resilient and deterministic ([56ceb91](https://github.com/RouHim/funkstrom/commit/56ceb91d6b216f65e53fd97260ee4806f6603778))

## [1.0.1](https://github.com/RouHim/funkstrom/compare/1.0.0...1.0.1) (2026-03-08)


### Bug Fixes

* **ci:** make container build work in GitHub Actions ([05ed75f](https://github.com/RouHim/funkstrom/commit/05ed75f8b05a0ea10024f1e7188774f3178923e5))

# 1.0.0 (2026-03-04)


### Bug Fixes

* **audio:** add FFmpeg stderr capture, exponential backoff, and log level adjustments to prevent log spam ([16adf95](https://github.com/RouHim/funkstrom/commit/16adf953f4c59ca8a07a9247c951531b4ad8022e))
* **audio:** map format names to correct FFmpeg muxers, fixing broken AAC stream ([6832bdc](https://github.com/RouHim/funkstrom/commit/6832bdc5eaa0cb8125228dba0e58625ba5005b64))
* **ci:** fix tag detection and add build-container main branch guard ([a39cac9](https://github.com/RouHim/funkstrom/commit/a39cac9970edf724bfb3578b8ef08b4fe71eb6ab))
* **ci:** grant release token permissions and skip docker publish without creds ([e9a3713](https://github.com/RouHim/funkstrom/commit/e9a37130531a200f3e7d62a292325957162d0461))
* **ci:** make e2e startup wait for stream readiness ([566ff17](https://github.com/RouHim/funkstrom/commit/566ff17f81eae838a12a5430691363f231490c0b))
* **ci:** stabilize e2e by priming stream before test script ([fa226eb](https://github.com/RouHim/funkstrom/commit/fa226eb3bbec8b68e1bdc1400d71d6e9007f39c1))
* **e2e:** align status assertions with current API schema ([5c4d593](https://github.com/RouHim/funkstrom/commit/5c4d5935cc1179301df3cadbc079a04529708b1b))
* improve CI trigger conditions and branch guards ([bb50644](https://github.com/RouHim/funkstrom/commit/bb50644494a628b2e18b8692362897df2f1a035f))
* resolve panics, improve error handling, and remove dead code across codebase ([534eace](https://github.com/RouHim/funkstrom/commit/534eace6fac606b32b73d1069c446284493eebc3))
* **web:** consolidate font-size values to 3 distinct sizes (1rem, 0.8rem, 1.5rem) ([fcdf32f](https://github.com/RouHim/funkstrom/commit/fcdf32ff7a9f69b085c7770febfccf5f519bc32a))
* **web:** normalize html base font-size to 1rem for consistent scale ([14d6fa6](https://github.com/RouHim/funkstrom/commit/14d6fa67aa4d99e6002f4126140393b1fa27744c))


### Features

* add Containerfile and update README with config volume mount ([acf37de](https://github.com/RouHim/funkstrom/commit/acf37def721fb5658a5a193d6db4a70999cf2a66))
* initial implementation of Funkstrom internet radio server ([81ce73d](https://github.com/RouHim/funkstrom/commit/81ce73d886c7ba78c8f61e31c72f5b4ae977b2d4))
* **web:** redesign UI with functional minimalism aesthetic ([3fed562](https://github.com/RouHim/funkstrom/commit/3fed5621e91df9f9226d4334fc6e76cea78f0264))
