# lyricwave CLI Usage

- Chinese version: [USAGE.zh-CN.md](./USAGE.zh-CN.md)

## 1. Install

Option A (recommended): download prebuilt package from [Releases](https://github.com/tianrking/lyricwave/releases).

Option B: build from source.

```bash
cargo build --workspace --release
```

## 2. Global Option

```bash
--audio-backend <ID>
--visual-backend <ID>
--config <FILE>
--profile <NAME>
--log-level <error|warn|info|debug|trace>
```

Current default is `cpal-native`.

### 2.1 Config file (optional)

Default location:
- macOS/Linux: `~/.config/lyricwave/config.toml`

Example:

```toml
[default]
sample_rate = 48000
channels = 2
fps = 30
source_lang = "auto"
target_lang = "zh"
asr_provider = "vibevoice"
translator_provider = "passthrough"
python_bin = "python"
model_path = "microsoft/VibeVoice-ASR"

[profiles.meeting]
target_lang = "en"
fps = 24
```

## 3. Four-Function Map

- Record Audio: section 4-6 (`capture system/app/apps-split`)
- Record Visual: section 10 (`visual system/app/apps-list/apps-split`)
- Speech To Text (ASR): section 7 (`pipeline asr-file`, `pipeline run-once`)
- Unified A/V + ASR: section 11 (`record system/app/apps-split`) + section 7

## 4. Discovery Commands

```bash
lyricwave backends list
lyricwave providers list
lyricwave devices list
lyricwave capture apps-list
```

`capture apps-list` prints active/candidate app processes for app capture.

## 5. System Capture

### 5.1 Timed capture

```bash
lyricwave capture system --out system.wav --seconds 10
lyricwave capture system --out system.flac --format flac --seconds 10
lyricwave capture system --out system.pcm --format pcm-s16-le --seconds 10
```

Non-WAV file outputs are captured through a temporary WAV and transcoded with ffmpeg.

### 5.2 Manual stop capture

```bash
lyricwave capture system --out system.wav
```

Stop by pressing `Enter` or `Ctrl+C`.

### 5.3 Useful options

```bash
--sample-rate <HZ>
--channels <N>
--input-device <HINT>
--no-prefer-loopback
--format <wav|flac|pcm-s16-le>
--stdout
```

### 5.4 Audio post-processing

```bash
lyricwave audio process \
  --input system.wav \
  --out system-clean.wav \
  --trim-silence \
  --normalize \
  --target-dbfs -1 \
  --silence-threshold-dbfs -45 \
  --padding-ms 120
```

### 5.5 Audio metadata

```bash
lyricwave audio tag \
  --input system-clean.wav \
  --out tagged.wav \
  --title "Song Title" \
  --artist "Artist" \
  --album "Album" \
  --lyrics-file synced.lrc
```

## 6. App Capture (Mixed Output)

Capture one or more selected apps into one audio output.

```bash
lyricwave capture app --out app.wav --name "Google Chrome" --seconds 10
lyricwave capture app --out app.flac --format flac --name "Google Chrome" --seconds 10
lyricwave capture app --out apps.wav --name "Google Chrome" --name "Music" --seconds 10
lyricwave capture app --out app.wav --pid 12345 --seconds 10
```

Key options:

```bash
--out <FILE>
--seconds <N>
--pid <PID>        # repeatable
--name <TEXT>      # repeatable, case-insensitive contains match
--sample-rate <HZ>
--channels <N>
--format <wav|flac|pcm-s16-le>
```

## 7. App Split Capture (Independent Files)

Export one audio file per selected process. Non-WAV formats are recorded as temporary WAV and transcoded with ffmpeg.

```bash
lyricwave capture apps-split \
  --out-dir /tmp/lyricwave-split \
  --seconds 10 \
  --name "Google Chrome" \
  --name "Music"
```

Also create one optional mixed WAV from all split files:

```bash
lyricwave capture apps-split \
  --out-dir /tmp/lyricwave-split \
  --seconds 10 \
  --all-active \
  --format flac \
  --mix-out /tmp/lyricwave-mix.wav
```

Key options:

```bash
--out-dir <DIR>
--seconds <N>
--all-active
--pid <PID>        # repeatable
--name <TEXT>      # repeatable
--mix-out <FILE>
--sample-rate <HZ>
--channels <N>
--format <wav|flac|pcm-s16-le>
```

## 8. Pipeline Commands

### 8.1 One-shot pipeline (capture -> ASR -> translation)

```bash
lyricwave pipeline run-once \
  --seconds 8 \
  --asr-provider vibevoice \
  --vibevoice-dir /absolute/path/to/VibeVoice \
  --python-bin python \
  --preprocess-audio \
  --target-lang zh \
  --translator-provider passthrough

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

### 8.2 File ASR

```bash
lyricwave pipeline asr-file \
  --audio /path/audio.wav \
  --asr-provider vibevoice \
  --vibevoice-dir /absolute/path/to/VibeVoice

lyricwave pipeline asr-file \
  --audio /path/audio.wav \
  --asr-provider mock \
  --event-out /tmp/audio.events.json

OPENAI_API_KEY=... lyricwave pipeline asr-file \
  --audio /path/audio.wav \
  --asr-provider openai \
  --subtitle-out /tmp/audio.vtt \
  --subtitle-format vtt \
  --subtitle-text both \
  --event-out /tmp/audio.events.json

DEEPGRAM_API_KEY=... lyricwave pipeline asr-file \
  --audio /path/audio.wav \
  --asr-provider deepgram

GROQ_API_KEY=... lyricwave pipeline asr-file \
  --audio /path/audio.wav \
  --asr-provider groq
```

## 9. Daemon Commands

What is this:
- `daemon` is for developers who want to build their own realtime overlay/client.
- If you just want recording + ASR, you can skip this section.

What each command does:
- `daemon run`: prints transcript events from `--text`, `--text-file`, `--audio`, or stdin, and can save transcript events with `--event-out`.
- `daemon serve`: starts a TCP server that streams text/audio ASR events to other programs.
- `daemon live`: captures system audio in chunks and can refresh a transcript event file with `--event-out`.

Typical use case:
- you write another app that reads live transcript events and renders subtitles on screen.

```bash
lyricwave daemon run --text "hello world" --target-lang zh --no-translate
lyricwave daemon run --text "hello" --text "world" --no-translate --event-out /tmp/daemon.events.json
lyricwave daemon run --audio /path/audio.wav --asr-provider openai --target-lang zh
lyricwave daemon live --chunk-seconds 8 --count 3 --asr-provider openai --no-translate --event-out /tmp/live.events.json
lyricwave daemon serve --text-file lines.txt --host 127.0.0.1 --port 7878 --target-lang zh
```

How to understand output:
- `daemon run` output is a stream of JSON objects, one event per line.
- `daemon serve` itself prints server status; your client receives JSON events from the TCP socket.

## 10. Platform Notes

### macOS
- `capture app` / `apps-split` require Screen Recording permission.
- If you see `SCStreamErrorDomain -3801`, grant permission in:
  - `System Settings -> Privacy & Security -> Screen Recording`

### Linux
- App capture depends on PulseAudio/PipeWire tools (`pactl`, `parecord`).

### Windows
- App capture uses WASAPI process loopback.
- The selected process must be actively producing audio while recording.

## 11. Visual Commands

```bash
lyricwave visual backends
lyricwave visual displays
lyricwave visual system --out screen.mp4 --seconds 10
lyricwave visual app --out chrome.mp4 --name "Google Chrome" --seconds 10
lyricwave visual apps-list
lyricwave visual apps-split --out-dir /tmp/visual-split --seconds 10 --all-active
```

Notes:
- `visual system` uses ffmpeg system screen capture and may require OS screen-recording permission.
- `visual app` / `visual apps-split` currently use display-capture fallback output while tagging the requested selectors; true native per-window/app crop capture is still pending.

## 12. Unified Record Session (Audio / Visual / A+V)

Use dedicated commands for system-level and app-level composition.

```bash
# system composition with mux output
lyricwave record system --audio-out system.wav --visual-out system-video.mp4 --mux-out system.mp4 --seconds 10

# app composition (single or multi selectors)
lyricwave record app --audio-out app.wav --visual-out app.mp4 --name "Google Chrome" --seconds 10
lyricwave record app --audio-out apps.wav --visual-out apps.mp4 --name "Chrome" --name "Music" --seconds 10

# split composition (one app => one audio + one visual file)
lyricwave record apps-split --out-dir /tmp/compose-split --seconds 10 --all-active

# manual stop (when command supports omitted --seconds): press Enter or Ctrl+C
lyricwave record app --audio-out app.wav --visual-out app.mp4 --name "Google Chrome"
```

Key options:

```bash
--audio-out <FILE>
--visual-out <FILE>
--mux-out <FILE>         # optional ffmpeg A/V mux output
--seconds <N>            # optional for `record app/system`, required for apps-split
--sample-rate <HZ>       # audio
--channels <N>           # audio
--input-device <HINT>    # audio
--no-prefer-loopback     # audio
--fps <N>                # visual
--display <HINT>         # visual
--pid <PID>              # app/apps-split selector, repeatable
--name <TEXT>            # app/apps-split selector, repeatable
--all-active             # apps-split selector source
--no-audio               # apps-split only
--no-visual              # apps-split only
```

## 13. Local HTTP API

```bash
lyricwave server run --host 127.0.0.1 --port 8787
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
# WebSocket examples:
# ws://127.0.0.1:8787/events/ws?text=line1%0Aline2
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

## 14. Plugins And Scheduling

```bash
lyricwave schedule command --at 23:30 -- pipeline run-once --seconds 30 --subtitle-out tonight.srt
lyricwave plugin init --dir ./plugins/my-plugin --id my-plugin
lyricwave plugin list --plugin-dir ./plugins
lyricwave plugin run --plugin-dir ./plugins my-plugin hello -- extra args
```

## 15. Lyrics Database

```bash
lyricwave lyrics search --query "still alive portal" --pretty
lyricwave lyrics search --track-name "Still Alive" --artist-name "Ellen McLain"
lyricwave lyrics search --query "still alive portal" --include-lyrics
lyricwave lyrics get --id 195 --out-lrc still-alive.lrc --pretty
lyricwave lyrics shift --input still-alive.lrc --out still-alive-fixed.lrc --offset-ms -250
lyricwave lyrics export --input still-alive-fixed.lrc --out still-alive.srt --format srt
lyricwave lyrics cue --lyrics-file plain-lyrics.txt --out timed.lrc --interval-ms 1800
lyricwave lyrics edit --input timed.lrc --out fixed.lrc --set-time 2=00:12.50 --set-text '3=updated line'
lyricwave lyrics karaoke --input fixed.lrc --audio captured.wav --offset-ms -250
```

## 16. Music Recognition

```bash
ACOUSTID_API_KEY=... lyricwave music identify --audio captured.wav --pretty
lyricwave music identify --audio captured.wav --api-key "$ACOUSTID_API_KEY" --fpcalc-bin fpcalc
ACOUSTID_API_KEY=... lyricwave music lyrics --audio captured.wav --out-lrc matched.lrc --pretty
ACOUSTID_API_KEY=... lyricwave music tag --audio captured.wav --out tagged.wav --include-lyrics --pretty
```
