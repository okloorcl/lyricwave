# lyricwave

<p align="center">
  <img src="https://img.shields.io/badge/Rust-2024%20Edition-black?logo=rust" alt="Rust" />
  <img src="https://img.shields.io/badge/CLI-Cross%20Platform-1f6feb" alt="CLI" />
  <img src="https://img.shields.io/github/actions/workflow/status/tianrking/lyricwave/ci.yml?branch=main&label=CI" alt="CI" />
  <img src="https://img.shields.io/github/actions/workflow/status/tianrking/lyricwave/release.yml?branch=main&label=Release" alt="Release" />
  <img src="https://img.shields.io/github/v/release/tianrking/lyricwave" alt="Latest Release" />
  <img src="https://img.shields.io/github/license/tianrking/lyricwave" alt="License" />
</p>

Cross-platform audio capture CLI for:
- system mix capture
- per-app capture (single/multiple)
- split per-app audio export (WAV/FLAC/raw PCM)
- ASR + translation pipeline integration

Language:
- English (this file)
- [简体中文 README](./README.zh-CN.md)

## First-Time Quick Start

If this is your first time, start with these 3 commands:

```bash
lyricwave capture system --out /tmp/system.wav --seconds 10
lyricwave visual system --out /tmp/system.mp4 --seconds 10
lyricwave record system --audio-out /tmp/a.wav --visual-out /tmp/v.mp4 --seconds 10
```

You can ignore `daemon` commands unless you are building your own overlay/app integration.

## Download And Use (Recommended)

Get prebuilt binaries from [Releases](https://github.com/tianrking/lyricwave/releases):

- Linux: `.tar.gz` for `x86_64/i686/aarch64/armv7` + `.deb` for `x86_64`
- macOS: `.tar.gz` for Intel + Apple Silicon
- Windows: `.zip` with `lyricwave.exe` for `x86_64/i686`

Then run:

```bash
lyricwave --help
```

Detailed CLI usage:
- [Usage Guide (English)](./docs/USAGE.md)
- [使用手册（中文）](./docs/USAGE.zh-CN.md)
- [Architecture (English)](./docs/ARCHITECTURE.md)
- [架构说明（中文）](./docs/ARCHITECTURE.zh-CN.md)

## Build From Source

```bash
cargo build --workspace --release
```

## Platform Support

| Capability | macOS | Linux | Windows |
|---|---|---|---|
| System mix capture (`capture system`) | Yes (loopback input/device required) | Yes (loopback/monitor input may be required) | Yes |
| Per-app capture (`capture app`) | Yes (ScreenCaptureKit, requires Screen Recording permission) | Yes (PulseAudio/PipeWire) | Yes (WASAPI process loopback) |
| Active app discovery (`capture apps-list`) | Yes (capture candidates from ScreenCaptureKit) | Yes (active sink-input processes) | Yes (active WASAPI session processes) |
| Split per-app audio (`capture apps-split`) | Yes | Yes | Yes |

## Feature Snapshot

### Audio
- device list + capability inspect
- auto input selection strategy: `hint > loopback > default > first`
- system capture to WAV, FLAC, raw PCM, or stdout PCM
- app capture (single or multiple selectors)
- split capture to independent per-process WAV files
- optional merged mix output from split files
- WAV post-processing for ASR readiness: normalize peak and trim leading/trailing silence

### Pipeline
- pluggable provider registry
- mock file/text ASR for offline testing
- offline VibeVoice file ASR integration (external repo)
- OpenAI file ASR integration (`OPENAI_API_KEY`, default model `whisper-1`)
- Deepgram file ASR integration (`DEEPGRAM_API_KEY`, default model `nova-3`)
- Groq file ASR integration (`GROQ_API_KEY`, default model `whisper-large-v3-turbo`)
- translators: `mock`, `passthrough`, `deepl`, `libretranslate`
- subtitle/lyrics export: SRT, VTT, LRC
- one-shot pipeline command (`pipeline run-once`)
- OpenAI text post-processing (`ai text`) for summaries, lyric polishing, translation polishing, and analysis

### Daemon
- For developers building a live overlay/client, not required for normal recording usage
- `daemon run`: print real events from `--text`, `--text-file`, `--audio`, or stdin; optionally save transcript events with `--event-out`
- `daemon serve`: expose real text/audio ASR events over TCP for external clients
- `daemon live`: capture system audio in chunks, run file ASR, and emit transcript JSON events; optionally refresh an event file with `--event-out`

### Local HTTP API
- `server run`: local JSON API for agents and other tools
- endpoints: `GET /health`, `GET /providers`, `POST /asr-file`, `POST /ai-text`, `POST /media/mux`, `GET /lyrics/search`, `GET /lyrics/{id}`, `GET /events/ws`

### Lyrics Database
- LRCLIB search and fetch commands
- save synchronized lyrics as `.lrc`
- LRC timestamp shifting and cue timing (`lyrics shift`, `lyrics cue`)
- export LRC timelines as SRT/VTT/LRC (`lyrics export`)
- terminal karaoke playback for timestamped LRC (`lyrics karaoke`)

### Music Recognition
- `fpcalc` + AcoustID lookup
- returns AcoustID score and MusicBrainz recording/release-group metadata

### Visual
- visual backend registry and platform routing (`visual` module)
- display discovery command (`visual displays`)
- system screen capture through ffmpeg (`visual system`)
- app routing entrypoint (`visual app`) remains native-backend dependent

### Composition (Top-Level Orchestration)
- unified A/V coordinator (`composition` module) for:
  - audio-only session
  - visual-only session
  - audio + visual parallel session
- optional ffmpeg mux output (`--mux-out`)

### Utilities
- scheduled nested Lyricwave command runner with delay, repeat, or wall-clock start time (`schedule command`)
- external command plugin scaffold, discovery, and execution (`plugin init`, `plugin list`, `plugin run`)
- FFmpeg media conversion and subtitle soft/hard muxing (`media convert`, `media subtitles`)

## Four Core Functions

### 1) Record Audio
Use this when you only need sound (system mix, single app, multi-app mix, or per-app split files).

Common scenarios:
- game/system sound recording
- browser/music app recording
- collect each app into independent audio files

Prerequisites:
- macOS app capture: grant Screen Recording permission for terminal host app
- Linux app capture: install `pactl` and `parecord`

Examples:

```bash
# system audio
lyricwave capture system --out system.wav --seconds 10
lyricwave capture system --out system.flac --format flac --seconds 10

# single app audio
lyricwave capture app --out chrome.wav --name "Google Chrome" --seconds 10
lyricwave capture app --out chrome.flac --format flac --name "Google Chrome" --seconds 10

# multi-app mixed audio
lyricwave capture app --out mixed.wav --name "Google Chrome" --name "Music" --seconds 10

# per-app independent audio files (+ optional merged mix)
lyricwave capture apps-split \
  --out-dir /tmp/audio-split \
  --seconds 10 \
  --all-active \
  --format flac \
  --mix-out /tmp/audio-mix.wav

# prepare recorded audio for ASR
lyricwave audio process \
  --input system.wav \
  --out system-clean.wav \
  --trim-silence \
  --normalize

# write metadata and embed lyrics text
lyricwave audio tag \
  --input system-clean.wav \
  --out tagged.wav \
  --title "Song Title" \
  --artist "Artist" \
  --lyrics-file still-alive.lrc
```

### 2) Record Visual (Screen/App Frames)
Use this when you only need image stream/frame output.

Common scenarios:
- screen-only recording
- app-oriented visual capture
- per-app independent visual files

Prerequisites:
- install `ffmpeg` and grant screen-recording permission where your OS requires it
- visual per-app commands currently use a display-capture fallback and tag the requested selectors; true native window/app cropping is still pending

Examples:

```bash
# system visual
lyricwave visual system --out system.mp4 --seconds 10

# single app visual
lyricwave visual app --out chrome.mp4 --name "Google Chrome" --seconds 10

# list active visual process candidates
lyricwave visual apps-list

# per-app independent visual files
lyricwave visual apps-split --out-dir /tmp/visual-split --seconds 10 --all-active
```

### 3) Speech To Text (ASR)
Use this when you need transcript output from captured audio.

Common scenarios:
- turn recorded audio into text
- run subtitle/transcript generation pipeline
- optional translation after ASR

Prerequisites:
- VibeVoice: prepare local repo path and Python runtime
- OpenAI: set `OPENAI_API_KEY`; optionally set `OPENAI_BASE_URL` or `OPENAI_TRANSCRIBE_MODEL`
- Deepgram: set `DEEPGRAM_API_KEY`; optionally set `DEEPGRAM_BASE_URL` or `DEEPGRAM_MODEL`
- Groq: set `GROQ_API_KEY`; optionally set `GROQ_BASE_URL` or `GROQ_MODEL`
- set provider options (`--asr-provider`, `--vibevoice-dir`, `--model-path`, `--openai-model`)

Examples:

```bash
# ASR from existing audio file
lyricwave pipeline asr-file \
  --audio /path/audio.wav \
  --asr-provider vibevoice \
  --vibevoice-dir /absolute/path/to/VibeVoice

# Offline smoke test provider
lyricwave pipeline asr-file \
  --audio /path/audio.wav \
  --asr-provider mock \
  --event-out /tmp/audio.events.json

# OpenAI ASR + bilingual SRT export
OPENAI_API_KEY=... lyricwave pipeline asr-file \
  --audio /path/audio.wav \
  --asr-provider openai \
  --subtitle-out /tmp/audio.srt \
  --subtitle-format srt \
  --subtitle-text both \
  --event-out /tmp/audio.events.json

# Deepgram ASR
DEEPGRAM_API_KEY=... lyricwave pipeline asr-file \
  --audio /path/audio.wav \
  --asr-provider deepgram

# Groq ASR
GROQ_API_KEY=... lyricwave pipeline asr-file \
  --audio /path/audio.wav \
  --asr-provider groq

# capture system audio -> ASR -> translation (one-shot)
lyricwave pipeline run-once \
  --seconds 8 \
  --asr-provider vibevoice \
  --vibevoice-dir /absolute/path/to/VibeVoice \
  --python-bin python \
  --preprocess-audio \
  --target-lang zh \
  --translator-provider passthrough

# capture system audio -> ASR only
lyricwave pipeline run-once \
  --seconds 8 \
  --asr-provider mock \
  --no-translate \
  --event-out /tmp/run-once.events.json

lyricwave pipeline events-to-subtitles \
  --events /tmp/run-once.events.json \
  --out /tmp/run-once.srt \
  --subtitle-format srt
```

### 4) Unified A/V Recording (Video Workflow)
Use this when you need audio + visual together, while still allowing separated files per app.

Common scenarios:
- system-level A/V recording
- selected app A/V recording
- per-app split A/V outputs
- then run ASR on produced audio files

Examples:

```bash
# system audio + visual together, then mux into one mp4
lyricwave record system \
  --audio-out system.wav \
  --visual-out system-video.mp4 \
  --mux-out system.mp4 \
  --seconds 10

# selected app audio + visual together
lyricwave record app --audio-out app.wav --visual-out app.mp4 --name "Google Chrome" --seconds 10

# split mode: each app => one audio + one visual output
lyricwave record apps-split --out-dir /tmp/compose-split --seconds 10 --all-active

# then run ASR on a generated audio file
lyricwave pipeline asr-file \
  --audio /tmp/compose-split/Google_Chrome-12345.wav \
  --asr-provider vibevoice \
  --vibevoice-dir /absolute/path/to/VibeVoice
```

## Local HTTP API

```bash
lyricwave server run --host 127.0.0.1 --port 8787
# Optional auth for every route except /health:
LYRICWAVE_API_TOKEN=secret lyricwave server run --host 127.0.0.1 --port 8787
lyricwave server run --host 127.0.0.1 --port 8787 --auth-token secret
lyricwave server run --host 127.0.0.1 --port 8787 \
  --auth-token secret \
  --tls-cert /path/cert.pem \
  --tls-key /path/key.pem

curl http://127.0.0.1:8787/health
curl http://127.0.0.1:8787/providers
curl -H 'Authorization: Bearer secret' http://127.0.0.1:8787/providers
curl 'http://127.0.0.1:8787/lyrics/search?q=still%20alive%20portal'
curl http://127.0.0.1:8787/lyrics/195
# websocket daemon-style event stream:
# ws://127.0.0.1:8787/events/ws?text=line1%0Aline2
# ws://127.0.0.1:8787/events/ws?text=line1%0Aline2&token=secret
# ws://127.0.0.1:8787/events/ws?audio=/path/audio.wav&asr_provider=openai&no_translate=true&token=secret

curl -X POST http://127.0.0.1:8787/asr-file \
  -H 'content-type: application/json' \
  -H 'Authorization: Bearer secret' \
  -d '{"audio":"/path/audio.wav","asr_provider":"openai","no_translate":true,"subtitle_out":"/tmp/audio.srt","event_out":"/tmp/audio.events.json"}'

curl -X POST http://127.0.0.1:8787/ai-text \
  -H 'content-type: application/json' \
  -H 'Authorization: Bearer secret' \
  -d '{"text":"hello lyricwave","instructions":"Summarize this text.","model":"gpt-5.2"}'

curl -X POST http://127.0.0.1:8787/media/mux \
  -H 'content-type: application/json' \
  -H 'Authorization: Bearer secret' \
  -d '{"visual":"/path/video.mp4","audio":"/path/audio.wav","out":"/path/merged.mp4"}'
```

## AI Text Processing

```bash
OPENAI_API_KEY=... lyricwave ai text \
  --task summarize \
  --input-file transcript.txt \
  --out summary.md

OPENAI_API_KEY=... lyricwave ai text \
  --task translate-polish \
  --target-lang zh \
  --input-file lyrics.txt \
  --out lyrics.zh.txt
```

## Lyrics Database

```bash
lyricwave lyrics search --query "still alive portal" --pretty
lyricwave lyrics search --track-name "Still Alive" --artist-name "Ellen McLain"
lyricwave lyrics get --id 195 --out-lrc still-alive.lrc --pretty
lyricwave lyrics shift --input still-alive.lrc --out still-alive-fixed.lrc --offset-ms -250
lyricwave lyrics export --input still-alive-fixed.lrc --out still-alive.srt --format srt
lyricwave lyrics cue --lyrics-file plain-lyrics.txt --out timed.lrc --interval-ms 1800
lyricwave lyrics edit --input timed.lrc --out fixed.lrc --set-time 2=00:12.50 --set-text '3=updated line'
lyricwave lyrics karaoke --input fixed.lrc --audio captured.wav --offset-ms -250
```

## Music Recognition

```bash
# Requires Chromaprint fpcalc and an AcoustID application API key
ACOUSTID_API_KEY=... lyricwave music identify --audio captured.wav --pretty
ACOUSTID_API_KEY=... lyricwave music lyrics --audio captured.wav --out-lrc matched.lrc --pretty
ACOUSTID_API_KEY=... lyricwave music tag --audio captured.wav --out tagged.wav --include-lyrics --pretty
```

## Scheduling, Plugins, And Media Utilities

```bash
lyricwave schedule command --delay-seconds 60 -- pipeline run-once --seconds 10 --asr-provider openai
lyricwave schedule command --at 23:30 -- pipeline run-once --seconds 30 --subtitle-out tonight.srt

lyricwave plugin init --dir ./plugins/my-plugin --id my-plugin
lyricwave plugin list --plugin-dir ./plugins
lyricwave plugin run --plugin-dir ./plugins my-plugin command-id -- extra args
lyricwave plugin run --plugin-dir ./plugins my-plugin command-id --timeout-seconds 30 -- extra args

lyricwave media convert --input input.wav --out output.opus --audio-codec libopus
lyricwave media mux --visual video.mp4 --audio audio.wav --out merged.mp4
lyricwave media subtitles --input video.mp4 --subtitles timed.srt --out subtitled.mkv --mode soft
lyricwave media subtitles --input video.mp4 --subtitles timed.srt --out burned.mp4 --mode burn
```

## CI And Release

- CI workflow: `.github/workflows/ci.yml`
- Release workflow: `.github/workflows/release.yml`
- Tag release trigger: push `v*` tag (example: `v0.1.0`)

## Architecture

- `crates/lyricwave-core`
  - `audio`: audio capture domain
  - `visual`: visual frame capture domain (display/window stream)
  - `composition`: top-level A/V session orchestration (compose audio/visual)
  - `pipeline`: ASR/translation processing domain (post-capture flow)
  - `service`: pipeline service helpers
- `crates/lyricwave-cli`
  - `cli.rs`: command model
  - `commands/*`: command handlers
  - `main.rs`: dispatcher


## Troubleshooting

### macOS `capture app` fails with `SCStreamErrorDomain -3801`
Enable `Screen Recording` permission for Terminal/host app:
- `System Settings -> Privacy & Security -> Screen Recording`

### Linux `capture app` fails
Check `pactl` / `parecord` availability and whether target app currently has active sink-input audio.

### Windows `capture app` gets empty output
Ensure the selected process is actively producing audio during recording and is not muted.
