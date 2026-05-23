# lyricwave CLI 使用手册

- English version: [USAGE.md](./USAGE.md)

## 1. 安装方式

方式 A（推荐）：从 [Releases](https://github.com/tianrking/lyricwave/releases) 下载对应平台预编译包。

方式 B：源码构建。

```bash
cargo build --workspace --release
```

## 2. 全局参数

```bash
--audio-backend <ID>
--visual-backend <ID>
--config <FILE>
--profile <NAME>
--log-level <error|warn|info|debug|trace>
```

当前默认后端为 `cpal-native`。

### 2.1 配置文件（可选）

默认路径：
- macOS/Linux：`~/.config/lyricwave/config.toml`

示例：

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

## 3. 四大功能导航

- 录制声音：第 5-7 节（`capture system/app/apps-split`）
- 录制画面：第 11 节（`visual system/app/apps-list/apps-split`）
- 声音转文字（ASR）：第 8 节（`pipeline asr-file`、`pipeline run-once`）
- 大一统音画+ASR：第 12 节（`record system/app/apps-split`）+ 第 8 节

## 4. 信息探测命令

```bash
lyricwave backends list
lyricwave providers list
lyricwave devices list
lyricwave capture apps-list
```

`capture apps-list` 用于列出当前活跃/可候选的应用进程。

## 5. 系统混音录制

### 5.1 定时录制

```bash
lyricwave capture system --out system.wav --seconds 10
lyricwave capture system --out system.flac --format flac --seconds 10
lyricwave capture system --out system.pcm --format pcm-s16-le --seconds 10
```

非 WAV 文件输出会先录制临时 WAV，再通过 ffmpeg 转码。

### 5.2 手动停止录制

```bash
lyricwave capture system --out system.wav
```

按 `Enter` 或 `Ctrl+C` 停止。

### 5.3 常用参数

```bash
--sample-rate <HZ>
--channels <N>
--input-device <HINT>
--no-prefer-loopback
--format <wav|flac|pcm-s16-le>
--stdout
```

### 5.4 音频后处理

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

### 5.5 音频元数据

```bash
lyricwave audio tag \
  --input system-clean.wav \
  --out tagged.wav \
  --title "Song Title" \
  --artist "Artist" \
  --album "Album" \
  --lyrics-file synced.lrc
```

## 6. 按应用录制（混合输出）

将一个或多个应用录到同一个音频文件。

```bash
lyricwave capture app --out app.wav --name "Google Chrome" --seconds 10
lyricwave capture app --out app.flac --format flac --name "Google Chrome" --seconds 10
lyricwave capture app --out apps.wav --name "Google Chrome" --name "Music" --seconds 10
lyricwave capture app --out app.wav --pid 12345 --seconds 10
```

关键参数：

```bash
--out <FILE>
--seconds <N>
--pid <PID>        # 可重复
--name <TEXT>      # 可重复，大小写不敏感的包含匹配
--sample-rate <HZ>
--channels <N>
--format <wav|flac|pcm-s16-le>
```

## 7. 多应用拆分录制（独立文件）

把每个目标应用分别导出为独立音频文件。非 WAV 格式会先录制临时 WAV，再通过 ffmpeg 转码。

```bash
lyricwave capture apps-split \
  --out-dir /tmp/lyricwave-split \
  --seconds 10 \
  --name "Google Chrome" \
  --name "Music"
```

可选再输出一个混合文件：

```bash
lyricwave capture apps-split \
  --out-dir /tmp/lyricwave-split \
  --seconds 10 \
  --all-active \
  --format flac \
  --mix-out /tmp/lyricwave-mix.wav
```

关键参数：

```bash
--out-dir <DIR>
--seconds <N>
--all-active
--pid <PID>        # 可重复
--name <TEXT>      # 可重复
--mix-out <FILE>
--sample-rate <HZ>
--channels <N>
--format <wav|flac|pcm-s16-le>
```

## 8. Pipeline 命令

### 8.1 一次性流水线（录音 -> ASR -> 翻译）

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

### 8.2 文件 ASR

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

## 9. Daemon 命令

这是干嘛的：
- `daemon` 是给开发者做“实时字幕浮窗/外部客户端”对接的。
- 如果你只想录音、录屏、ASR，直接跳过这一节即可。

两个命令的区别：
- `daemon run`：从 `--text`、`--text-file`、`--audio` 或 stdin 读取真实事件源，在终端输出 JSON lines，也可以用 `--event-out` 保存事件。
- `daemon serve`：启动一个 TCP 服务，把文本/音频 ASR 事件推送给别的程序。
- `daemon live`：按分块录制系统声音并 ASR，也可以用 `--event-out` 持续刷新事件文件。

常见场景：
- 你自己写一个客户端，实时接收事件并渲染字幕/翻译。

```bash
lyricwave daemon run --text "hello world" --target-lang zh --no-translate
lyricwave daemon run --text "hello" --text "world" --no-translate --event-out /tmp/daemon.events.json
lyricwave daemon run --audio /path/audio.wav --asr-provider openai --target-lang zh
lyricwave daemon live --chunk-seconds 8 --count 3 --asr-provider openai --no-translate --event-out /tmp/live.events.json
lyricwave daemon serve --text-file lines.txt --host 127.0.0.1 --port 7878 --target-lang zh
```

怎么看输出：
- `daemon run`：终端里会看到一行一行 JSON 事件。
- `daemon serve`：终端主要显示服务状态；事件会发给连接该端口的客户端。

## 10. 平台说明

### macOS
- `capture app` / `apps-split` 需要“屏幕录制”权限。
- 若出现 `SCStreamErrorDomain -3801`：
  - 打开 `系统设置 -> 隐私与安全性 -> 屏幕录制` 授权。

### Linux
- 按应用录制依赖 PulseAudio/PipeWire 工具（`pactl`、`parecord`）。

### Windows
- 按应用录制使用 WASAPI process loopback。
- 目标进程必须在录制期间真实发声。

## 11. Visual 命令

```bash
lyricwave visual backends
lyricwave visual displays
lyricwave visual system --out screen.mp4 --seconds 10
lyricwave visual app --out chrome.mp4 --name "Google Chrome" --seconds 10
lyricwave visual apps-list
lyricwave visual apps-split --out-dir /tmp/visual-split --seconds 10 --all-active
```

说明：
- `visual system` 使用 ffmpeg 做系统录屏，可能需要系统屏幕录制权限。
- `visual app` / `visual apps-split` 当前会输出显示器录制 fallback，并标记请求的选择器；真正原生窗口/应用裁切仍待补齐。

## 12. 统一录制会话（音频 / 画面 / 音画联合）

通过分层命令执行系统级与应用级音画联合录制。

```bash
# 系统级音画合成，并输出 mux 后的 mp4
lyricwave record system --audio-out system.wav --visual-out system-video.mp4 --mux-out system.mp4 --seconds 10

# 应用级音画合成（可单选也可多选）
lyricwave record app --audio-out app.wav --visual-out app.mp4 --name "Google Chrome" --seconds 10
lyricwave record app --audio-out apps.wav --visual-out apps.mp4 --name "Chrome" --name "Music" --seconds 10

# 应用级拆分（每个应用输出一份音频+一份画面）
lyricwave record apps-split --out-dir /tmp/compose-split --seconds 10 --all-active

# 手动停止（不传 --seconds）：按 Enter 或 Ctrl+C
lyricwave record app --audio-out app.wav --visual-out app.mp4 --name "Google Chrome"
```

关键参数：

```bash
--audio-out <FILE>
--visual-out <FILE>
--mux-out <FILE>         # 可选 ffmpeg 音画合成输出
--seconds <N>            # `record app/system` 可选；apps-split 必填
--sample-rate <HZ>       # 音频
--channels <N>           # 音频
--input-device <HINT>    # 音频
--no-prefer-loopback     # 音频
--fps <N>                # 画面
--display <HINT>         # 画面
--pid <PID>              # app/apps-split 选择器，可重复
--name <TEXT>            # app/apps-split 选择器，可重复
--all-active             # apps-split 从活跃进程选择
--no-audio               # apps-split 专用
--no-visual              # apps-split 专用
```

## 13. 本地 HTTP API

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
# WebSocket 示例：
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

## 14. 插件与定时任务

```bash
lyricwave schedule command --at 23:30 -- pipeline run-once --seconds 30 --subtitle-out tonight.srt
lyricwave plugin init --dir ./plugins/my-plugin --id my-plugin
lyricwave plugin list --plugin-dir ./plugins
lyricwave plugin run --plugin-dir ./plugins my-plugin hello -- extra args
```

## 15. 在线歌词库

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

## 16. 音乐识别

```bash
ACOUSTID_API_KEY=... lyricwave music identify --audio captured.wav --pretty
lyricwave music identify --audio captured.wav --api-key "$ACOUSTID_API_KEY" --fpcalc-bin fpcalc
ACOUSTID_API_KEY=... lyricwave music lyrics --audio captured.wav --out-lrc matched.lrc --pretty
ACOUSTID_API_KEY=... lyricwave music tag --audio captured.wav --out tagged.wav --include-lyrics --pretty
```
