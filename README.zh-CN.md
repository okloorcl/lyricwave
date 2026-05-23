# lyricwave

<p align="center">
  <img src="https://img.shields.io/badge/Rust-2024%20Edition-black?logo=rust" alt="Rust" />
  <img src="https://img.shields.io/badge/CLI-跨平台-1f6feb" alt="CLI" />
  <img src="https://img.shields.io/github/actions/workflow/status/tianrking/lyricwave/ci.yml?branch=main&label=CI" alt="CI" />
  <img src="https://img.shields.io/github/actions/workflow/status/tianrking/lyricwave/release.yml?branch=main&label=Release" alt="Release" />
  <img src="https://img.shields.io/github/v/release/tianrking/lyricwave" alt="Latest Release" />
  <img src="https://img.shields.io/github/license/tianrking/lyricwave" alt="License" />
</p>

一个跨平台音频采集 CLI，支持：
- 系统混音录制
- 按应用录制（单个/多个）
- 多应用拆分导出（每个应用独立音频文件，支持 WAV/FLAC/raw PCM）
- ASR 与翻译流水线集成
- 字幕/歌词文件输出（SRT/VTT/LRC）、事件 JSON 输出、LRC 导出与 karaoke 预览
- 本地 HTTP API、插件脚手架、定时任务、FFmpeg 媒体封装

语言版本：
- [English README](./README.md)
- 中文（当前）

## 第一次使用，先跑这 3 条

如果你是第一次用，先跑这 3 条最直观：

```bash
lyricwave capture system --out /tmp/system.wav --seconds 10
lyricwave visual system --out /tmp/system.mp4 --seconds 10
lyricwave record system --audio-out /tmp/a.wav --visual-out /tmp/v.mp4 --seconds 10
```

`daemon` 命令是给开发者做“实时浮窗/外部客户端”对接用的，普通录制可以直接忽略；需要事件文件时可用 `--event-out`。

## 下载即用（推荐）

从 [Releases](https://github.com/tianrking/lyricwave/releases) 下载对应平台包：

- Linux：`x86_64/i686/aarch64/armv7` 的 `.tar.gz`，`x86_64` 另有 `.deb`
- macOS：Intel / Apple Silicon 的 `.tar.gz`
- Windows：`x86_64/i686` 的 `.zip`（内含 `lyricwave.exe`）

下载后直接运行：

```bash
lyricwave --help
```

详细 CLI 手册：
- [Usage Guide (English)](./docs/USAGE.md)
- [使用手册（中文）](./docs/USAGE.zh-CN.md)
- [Architecture (English)](./docs/ARCHITECTURE.md)
- [架构说明（中文）](./docs/ARCHITECTURE.zh-CN.md)

## 从源码构建

```bash
cargo build --workspace --release
```

## 平台支持

| 能力 | macOS | Linux | Windows |
|---|---|---|---|
| 系统混音录制（`capture system`） | 支持（通常需要回环输入设备） | 支持（可能需要 monitor/loopback 输入） | 支持 |
| 按应用录制（`capture app`） | 支持（ScreenCaptureKit，需要屏幕录制权限） | 支持（PulseAudio/PipeWire） | 支持（WASAPI process loopback） |
| 当前活跃应用发现（`capture apps-list`） | 支持（基于 ScreenCaptureKit 可采集应用候选） | 支持（基于 sink-input 活跃进程） | 支持（基于 WASAPI session 活跃进程） |
| 多应用拆分导出（`capture apps-split`） | 支持 | 支持 | 支持 |

## 四大核心功能

### 1）录制声音（Audio）
只要声音，不要画面时使用。支持系统整体、单应用、多应用混合、多应用独立文件。

常见场景：
- 游戏/系统声音录制
- 浏览器/音乐播放器录制
- 每个应用分别导出独立音频文件

前置配置：
- macOS 按应用录制需要给终端宿主授权“屏幕录制”
- Linux 按应用录制需要 `pactl`、`parecord`

示例：

```bash
# 系统声音
lyricwave capture system --out system.wav --seconds 10
lyricwave capture system --out system.flac --format flac --seconds 10

# 单应用声音
lyricwave capture app --out chrome.wav --name "Google Chrome" --seconds 10
lyricwave capture app --out chrome.flac --format flac --name "Google Chrome" --seconds 10

# 多应用混合声音
lyricwave capture app --out mixed.wav --name "Google Chrome" --name "Music" --seconds 10

# 多应用独立声音文件（可选再输出一个混合文件）
lyricwave capture apps-split \
  --out-dir /tmp/audio-split \
  --seconds 10 \
  --all-active \
  --format flac \
  --mix-out /tmp/audio-mix.wav

# ASR 前音频整理：去首尾静音 + 峰值归一化
lyricwave audio process \
  --input system.wav \
  --out system-clean.wav \
  --trim-silence \
  --normalize

# 写入音频元数据并嵌入歌词文本
lyricwave audio tag \
  --input system-clean.wav \
  --out tagged.wav \
  --title "Song Title" \
  --artist "Artist" \
  --lyrics-file still-alive.lrc
```

### 2）录制画面（Visual）
只要画面流，不要声音时使用。支持系统画面、指定应用画面、多应用独立画面文件。

常见场景：
- 纯录屏
- 指定应用画面采集
- 每个应用画面单独输出

前置配置：
- 安装 `ffmpeg`，并按系统要求授予屏幕录制权限
- 按应用画面命令当前会降级为显示器录制，并在结果中标记请求的选择器；真正原生窗口/应用裁切仍待补齐

示例：

```bash
# 系统画面
lyricwave visual system --out system.mp4 --seconds 10

# 单应用画面
lyricwave visual app --out chrome.mp4 --name "Google Chrome" --seconds 10

# 查看可选画面应用
lyricwave visual apps-list

# 多应用独立画面文件
lyricwave visual apps-split --out-dir /tmp/visual-split --seconds 10 --all-active
```

### 3）声音转文字（ASR）
把录音文件转成文本，可选再翻译。

常见场景：
- 录音生成转写文本
- 字幕/会议记录生成
- ASR 后再接翻译

前置配置：
- `mock` provider 可用于离线 smoke test，不需要 API key 或 Python 环境
- VibeVoice：准备本地仓库目录和 Python 运行环境
- OpenAI：设置 `OPENAI_API_KEY`，可选设置 `OPENAI_BASE_URL` 或 `OPENAI_TRANSCRIBE_MODEL`
- Deepgram：设置 `DEEPGRAM_API_KEY`，可选设置 `DEEPGRAM_BASE_URL` 或 `DEEPGRAM_MODEL`
- Groq：设置 `GROQ_API_KEY`，可选设置 `GROQ_BASE_URL` 或 `GROQ_MODEL`
- 配置 provider 参数（`--asr-provider`、`--vibevoice-dir`、`--model-path`、`--openai-model`）

示例：

```bash
# 已有音频文件 -> ASR
lyricwave pipeline asr-file \
  --audio /path/audio.wav \
  --asr-provider vibevoice \
  --vibevoice-dir /absolute/path/to/VibeVoice

# 离线 smoke test provider
lyricwave pipeline asr-file \
  --audio /path/audio.wav \
  --asr-provider mock \
  --event-out /tmp/audio.events.json

# OpenAI ASR + 双语 SRT 导出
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

# 录制系统声音 -> ASR -> 翻译（一条命令）
lyricwave pipeline run-once \
  --seconds 8 \
  --asr-provider vibevoice \
  --vibevoice-dir /absolute/path/to/VibeVoice \
  --python-bin python \
  --preprocess-audio \
  --target-lang zh \
  --translator-provider passthrough

# 录制系统声音 -> 只做 ASR，并保存事件文件
lyricwave pipeline run-once \
  --seconds 8 \
  --asr-provider mock \
  --no-translate \
  --event-out /tmp/run-once.events.json

# 事件 JSON -> 字幕文件
lyricwave pipeline events-to-subtitles \
  --events /tmp/run-once.events.json \
  --out /tmp/run-once.srt \
  --subtitle-format srt
```

### 4）大一统：音画一起（Video Workflow）
需要声音+画面一起时使用。支持系统级、指定应用级、按应用拆分输出；并可继续接 ASR。

常见场景：
- 系统级音画录制
- 指定应用音画录制
- 每个应用分别输出音频+画面
- 对生成音频继续做 ASR

示例：

```bash
# 系统级音画，并合成为一个 mp4
lyricwave record system \
  --audio-out system.wav \
  --visual-out system-video.mp4 \
  --mux-out system.mp4 \
  --seconds 10

# 指定应用音画
lyricwave record app --audio-out app.wav --visual-out app.mp4 --name "Google Chrome" --seconds 10

# 按应用拆分（每个应用输出一份 audio + 一份 visual）
lyricwave record apps-split --out-dir /tmp/compose-split --seconds 10 --all-active

# 对拆分出来的音频继续做 ASR
lyricwave pipeline asr-file \
  --audio /tmp/compose-split/Google_Chrome-12345.wav \
  --asr-provider vibevoice \
  --vibevoice-dir /absolute/path/to/VibeVoice
```

## 本地 HTTP API

```bash
lyricwave server run --host 127.0.0.1 --port 8787
# 可选认证：除 /health 外所有接口都要求 token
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
# WebSocket daemon 风格事件流：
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

## AI 文本处理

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

## 在线歌词库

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

## 音乐识别

```bash
# 需要安装 Chromaprint fpcalc，并准备 AcoustID application API key
ACOUSTID_API_KEY=... lyricwave music identify --audio captured.wav --pretty
ACOUSTID_API_KEY=... lyricwave music lyrics --audio captured.wav --out-lrc matched.lrc --pretty
ACOUSTID_API_KEY=... lyricwave music tag --audio captured.wav --out tagged.wav --include-lyrics --pretty
```

## 定时、插件与媒体工具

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

## CI 与发版

- CI 工作流：`.github/workflows/ci.yml`
- Release 工作流：`.github/workflows/release.yml`
- 打标签触发发版：`v*`（例如 `v0.1.0`）

## 架构摘要

- `crates/lyricwave-core`
  - `audio`：音频采集域
  - `visual`：画面帧采集域（显示器/窗口流）
  - `composition`：A/V 顶层会话编排（组合 audio/visual）
  - `pipeline`：ASR/翻译处理域（采集后的处理流）
  - `service`：pipeline 服务辅助层
- `crates/lyricwave-cli`
  - `cli.rs`：命令模型定义
  - `commands/*`：各命令处理器
  - `main.rs`：命令分发


## 常见问题

### macOS `capture app` 报 `SCStreamErrorDomain -3801`
这是系统权限（TCC）问题，请到：
- `系统设置 -> 隐私与安全性 -> 屏幕录制`
给 Terminal/宿主应用授权。

### Linux `capture app` 失败
检查：
- `pactl` / `parecord` 是否已安装
- 目标应用是否当前正在发声（有活跃 sink-input）

### Windows `capture app` 输出空白
检查：
- 目标进程是否在录制期间持续发声
- 目标是否被静音或被企业安全策略限制
