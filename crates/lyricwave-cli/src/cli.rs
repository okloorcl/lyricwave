use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};
use lyricwave_core::audio::CaptureFormat;
use lyricwave_core::subtitles::{SubtitleFormat, SubtitleText};

#[derive(Parser, Debug)]
#[command(
    name = "lyricwave",
    version,
    about = "Cross-platform system audio capture and subtitle pipeline CLI"
)]
pub struct Cli {
    /// Audio backend id used for capture/device commands.
    #[arg(long, global = true, default_value = "cpal-native")]
    pub audio_backend: String,
    /// Visual backend id used for visual commands.
    #[arg(
        long = "visual-backend",
        global = true,
        default_value = "platform-native"
    )]
    pub visual_backend: String,
    /// Optional config file path (TOML).
    #[arg(long, global = true)]
    pub config: Option<PathBuf>,
    /// Profile name inside config file.
    #[arg(long, global = true, default_value = "default")]
    pub profile: String,
    /// Logging verbosity.
    #[arg(long, global = true, value_enum, default_value_t = LogLevelArg::Info)]
    pub log_level: LogLevelArg,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// AI text post-processing for transcripts and lyrics
    Ai {
        #[command(subcommand)]
        command: AiCommands,
    },
    /// Process existing audio files for ASR readiness
    Audio {
        #[command(subcommand)]
        command: AudioCommands,
    },
    /// List available audio backends
    Backends {
        #[command(subcommand)]
        command: BackendCommands,
    },
    /// List available ASR/translation providers
    Providers {
        #[command(subcommand)]
        command: ProviderCommands,
    },
    /// Discover and run Lyricwave plugins
    Plugin {
        #[command(subcommand)]
        command: PluginCommands,
    },
    /// Inspect audio devices and backend capability
    Devices {
        #[command(subcommand)]
        command: DeviceCommands,
    },
    /// Capture system output (loopback)
    Capture {
        #[command(subcommand)]
        command: CaptureCommands,
    },
    /// Run subtitle + translation pipeline demo
    Pipeline {
        #[command(subcommand)]
        command: PipelineCommands,
    },
    /// Search and fetch lyrics from online sources
    Lyrics {
        #[command(subcommand)]
        command: LyricsCommands,
    },
    /// Identify music recordings from audio fingerprints
    Music {
        #[command(subcommand)]
        command: MusicCommands,
    },
    /// FFmpeg-powered media conversion and subtitle operations
    Media {
        #[command(subcommand)]
        command: MediaCommands,
    },
    /// Emit daemon events as JSON lines for overlays
    Daemon {
        #[command(subcommand)]
        command: DaemonCommands,
    },
    /// Visual backend/device/capture commands
    Visual {
        #[command(subcommand)]
        command: VisualCommands,
    },
    /// Unified composition session (audio-only / visual-only / audio+visual)
    Record {
        #[command(subcommand)]
        command: RecordCommands,
    },
    /// Run local HTTP API for agent/tool integration
    Server {
        #[command(subcommand)]
        command: ServerCommands,
    },
    /// Schedule delayed or repeated Lyricwave commands
    Schedule {
        #[command(subcommand)]
        command: ScheduleCommands,
    },
}

#[derive(Subcommand, Debug)]
pub enum AiCommands {
    /// Process text with the OpenAI Responses API.
    Text {
        /// Inline input text. Use --input-file for longer transcripts.
        #[arg(long)]
        text: Option<String>,
        /// Read input text from a UTF-8 file.
        #[arg(long)]
        input_file: Option<PathBuf>,
        /// Optional output file. Prints to stdout when omitted.
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long, value_enum, default_value_t = AiTextTaskArg::Summarize)]
        task: AiTextTaskArg,
        /// Target language for translation/polishing tasks.
        #[arg(long, default_value = "zh")]
        target_lang: String,
        /// Custom instruction used with --task custom.
        #[arg(long)]
        prompt: Option<String>,
        /// OpenAI model for Responses API text processing.
        #[arg(long, default_value = "gpt-5.2")]
        model: String,
        #[arg(long)]
        max_output_tokens: Option<u32>,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum AiTextTaskArg {
    Summarize,
    PolishLyrics,
    TranslatePolish,
    Analyze,
    Custom,
}

#[derive(Subcommand, Debug)]
pub enum AudioCommands {
    /// Process a WAV file with normalization and/or silence trimming.
    Process {
        /// Input WAV file.
        #[arg(long)]
        input: PathBuf,
        /// Output WAV file.
        #[arg(long)]
        out: PathBuf,
        /// Normalize peak level.
        #[arg(long, default_value_t = false)]
        normalize: bool,
        /// Peak target for normalization.
        #[arg(long, default_value_t = -1.0)]
        target_dbfs: f32,
        /// Trim leading and trailing silence.
        #[arg(long, default_value_t = false)]
        trim_silence: bool,
        /// Silence threshold for trimming.
        #[arg(long, default_value_t = -45.0)]
        silence_threshold_dbfs: f32,
        /// Preserve this much audio around detected non-silence.
        #[arg(long, default_value_t = 120)]
        padding_ms: u32,
    },
    /// Write audio metadata using ffmpeg stream copy.
    Tag {
        #[arg(long)]
        input: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        artist: Option<String>,
        #[arg(long)]
        album: Option<String>,
        #[arg(long)]
        comment: Option<String>,
        /// Read lyrics text from this file and write it as lyrics metadata.
        #[arg(long)]
        lyrics_file: Option<PathBuf>,
    },
}

#[derive(Subcommand, Debug)]
pub enum ProviderCommands {
    /// List provider catalog and setup requirements
    List,
}

#[derive(Subcommand, Debug)]
pub enum PluginCommands {
    /// Create a starter lyricwave-plugin.toml and shell command.
    Init {
        /// Plugin directory to create or populate.
        #[arg(long)]
        dir: PathBuf,
        /// Plugin id written to lyricwave-plugin.toml.
        #[arg(long)]
        id: String,
        /// Human-readable plugin name. Defaults to --id.
        #[arg(long)]
        name: Option<String>,
        /// Starter command id.
        #[arg(long, default_value = "hello")]
        command_id: String,
        /// Overwrite existing scaffold files.
        #[arg(long, default_value_t = false)]
        force: bool,
    },
    /// List plugins from default directories and --plugin-dir values.
    List {
        /// Extra plugin directory or manifest path. Repeatable.
        #[arg(long)]
        plugin_dir: Vec<PathBuf>,
    },
    /// Run a plugin command.
    Run {
        /// Extra plugin directory or manifest path. Repeatable.
        #[arg(long)]
        plugin_dir: Vec<PathBuf>,
        /// Plugin id from lyricwave-plugin.toml.
        plugin: String,
        /// Command id from lyricwave-plugin.toml.
        command: String,
        /// Override command timeout in seconds. Manifest timeout_seconds is used when omitted.
        #[arg(long)]
        timeout_seconds: Option<u64>,
        /// Extra arguments appended after manifest args.
        #[arg(trailing_var_arg = true)]
        args: Vec<String>,
    },
}

#[derive(Subcommand, Debug)]
pub enum BackendCommands {
    /// List audio backend catalog
    List,
}

#[derive(Subcommand, Debug)]
pub enum DeviceCommands {
    /// List output/input devices
    List,
}

#[derive(Subcommand, Debug)]
pub enum CaptureCommands {
    /// Start system capture to file or stdout
    System {
        /// Output file path. Required unless --stdout is set.
        #[arg(long)]
        out: Option<PathBuf>,

        /// Stream raw PCM to stdout instead of writing file.
        #[arg(long, default_value_t = false)]
        stdout: bool,

        /// Capture duration in seconds.
        #[arg(long)]
        seconds: Option<u32>,

        /// Optional target sample rate.
        #[arg(long)]
        sample_rate: Option<u32>,

        /// Optional target channel count.
        #[arg(long)]
        channels: Option<u16>,

        /// Capture format when writing files.
        #[arg(long, value_enum, default_value_t = FileFormatArg::Wav)]
        format: FileFormatArg,

        /// Platform input hint (macOS e.g. :0, Linux monitor source, Windows endpoint name).
        #[arg(long)]
        input_device: Option<String>,
        /// Disable loopback-first auto selection.
        #[arg(long, default_value_t = false)]
        no_prefer_loopback: bool,
    },
    /// Capture audio from selected app processes (macOS ScreenCaptureKit or Linux Pulse/PipeWire).
    App {
        /// Output audio file path.
        #[arg(long)]
        out: PathBuf,

        /// Capture duration in seconds; omit for manual stop.
        #[arg(long)]
        seconds: Option<u32>,

        /// Optional target sample rate.
        #[arg(long)]
        sample_rate: Option<u32>,

        /// Optional target channel count.
        #[arg(long)]
        channels: Option<u16>,

        /// Capture format when writing files.
        #[arg(long, value_enum, default_value_t = FileFormatArg::Wav)]
        format: FileFormatArg,

        /// Match by process id (repeatable).
        #[arg(long)]
        pid: Vec<u32>,

        /// Match by application name contains (repeatable, case-insensitive).
        #[arg(long)]
        name: Vec<String>,
    },
    /// List active audio processes that backend can detect.
    AppsList,
    /// Capture multiple app processes into independent files, with optional mixed output.
    AppsSplit {
        /// Directory for per-process audio files.
        #[arg(long)]
        out_dir: PathBuf,
        /// Capture duration in seconds.
        #[arg(long)]
        seconds: u32,
        /// Optional target sample rate.
        #[arg(long)]
        sample_rate: Option<u32>,
        /// Optional target channel count.
        #[arg(long)]
        channels: Option<u16>,
        /// Capture format when writing files.
        #[arg(long, value_enum, default_value_t = FileFormatArg::Wav)]
        format: FileFormatArg,
        /// Match by process id (repeatable).
        #[arg(long)]
        pid: Vec<u32>,
        /// Match by application name contains (repeatable, case-insensitive).
        #[arg(long)]
        name: Vec<String>,
        /// Capture all currently active audio processes.
        #[arg(long, default_value_t = false)]
        all_active: bool,
        /// Optional mixed output file generated from captured split files.
        #[arg(long)]
        mix_out: Option<PathBuf>,
    },
}

#[derive(Subcommand, Debug)]
pub enum PipelineCommands {
    /// Demo translation pipeline using selected providers.
    Demo {
        #[arg(long)]
        text: String,
        #[arg(long, default_value = "auto")]
        source_lang: String,
        #[arg(long, default_value = "zh")]
        target_lang: String,
        #[arg(long, default_value = "mock")]
        asr_provider: String,
        #[arg(long, default_value = "passthrough")]
        translator_provider: String,
    },
    /// File ASR with provider selection (local or online in future).
    AsrFile {
        #[arg(long)]
        audio: PathBuf,
        #[arg(long, default_value = "vibevoice")]
        asr_provider: String,
        #[arg(long)]
        vibevoice_dir: Option<PathBuf>,
        #[arg(long, default_value = "microsoft/VibeVoice-ASR")]
        model_path: String,
        #[arg(long, default_value = "python")]
        python_bin: String,
        /// OpenAI transcription model used by --asr-provider openai.
        #[arg(long, default_value = "whisper-1")]
        openai_model: String,
        #[arg(long, default_value = "auto")]
        source_lang: String,
        #[arg(long, default_value = "zh")]
        target_lang: String,
        #[arg(long, default_value = "passthrough")]
        translator_provider: String,
        #[arg(long, default_value_t = false)]
        no_translate: bool,
        /// Optional subtitle/lyrics output path.
        #[arg(long)]
        subtitle_out: Option<PathBuf>,
        /// Subtitle/lyrics file format.
        #[arg(long, value_enum, default_value_t = SubtitleFormatArg::Srt)]
        subtitle_format: SubtitleFormatArg,
        /// Which text to write to subtitle/lyrics files.
        #[arg(long, value_enum, default_value_t = SubtitleTextArg::Both)]
        subtitle_text: SubtitleTextArg,
        /// Optional JSON output path for transcript timeline events.
        #[arg(long)]
        event_out: Option<PathBuf>,
    },
    /// End-to-end one-shot flow: capture system audio, transcribe, then translate.
    RunOnce {
        /// Capture duration in seconds.
        #[arg(long, default_value_t = 8)]
        seconds: u32,
        /// Optional path to keep captured wav. If omitted, uses temp file.
        #[arg(long)]
        audio_out: Option<PathBuf>,
        /// Keep temp captured file when --audio-out is not provided.
        #[arg(long, default_value_t = false)]
        keep_temp_audio: bool,
        /// Trim silence and normalize captured audio before ASR.
        #[arg(long, default_value_t = false)]
        preprocess_audio: bool,
        /// Peak target for --preprocess-audio normalization.
        #[arg(long, default_value_t = -1.0)]
        preprocess_target_dbfs: f32,
        /// Silence threshold for --preprocess-audio trimming.
        #[arg(long, default_value_t = -45.0)]
        preprocess_silence_threshold_dbfs: f32,
        /// ASR file provider id.
        #[arg(long, default_value = "vibevoice")]
        asr_provider: String,
        /// Required for vibevoice provider.
        #[arg(long)]
        vibevoice_dir: Option<PathBuf>,
        #[arg(long, default_value = "microsoft/VibeVoice-ASR")]
        model_path: String,
        #[arg(long, default_value = "python")]
        python_bin: String,
        /// OpenAI transcription model used by --asr-provider openai.
        #[arg(long, default_value = "whisper-1")]
        openai_model: String,
        #[arg(long, default_value = "auto")]
        source_lang: String,
        #[arg(long, default_value = "zh")]
        target_lang: String,
        #[arg(long, default_value = "passthrough")]
        translator_provider: String,
        #[arg(long, default_value_t = false)]
        no_translate: bool,
        /// Optional input device hint for capture backend.
        #[arg(long)]
        input_device: Option<String>,
        /// Disable loopback-first auto selection.
        #[arg(long, default_value_t = false)]
        no_prefer_loopback: bool,
        #[arg(long)]
        sample_rate: Option<u32>,
        #[arg(long)]
        channels: Option<u16>,
        /// Optional subtitle/lyrics output path.
        #[arg(long)]
        subtitle_out: Option<PathBuf>,
        /// Subtitle/lyrics file format.
        #[arg(long, value_enum, default_value_t = SubtitleFormatArg::Srt)]
        subtitle_format: SubtitleFormatArg,
        /// Which text to write to subtitle/lyrics files.
        #[arg(long, value_enum, default_value_t = SubtitleTextArg::Both)]
        subtitle_text: SubtitleTextArg,
        /// Optional JSON output path for transcript timeline events.
        #[arg(long)]
        event_out: Option<PathBuf>,
    },
    /// Render transcript event JSON as subtitles/lyrics.
    EventsToSubtitles {
        /// JSON file containing an array of TranscriptEvent objects.
        #[arg(long)]
        events: PathBuf,
        /// Output subtitle/lyrics file path.
        #[arg(long)]
        out: PathBuf,
        /// Subtitle/lyrics file format.
        #[arg(long, value_enum, default_value_t = SubtitleFormatArg::Srt)]
        subtitle_format: SubtitleFormatArg,
        /// Which text to write to subtitle/lyrics files.
        #[arg(long, value_enum, default_value_t = SubtitleTextArg::Both)]
        subtitle_text: SubtitleTextArg,
    },
}

#[derive(Subcommand, Debug)]
pub enum LyricsCommands {
    /// Search LRCLIB lyrics records.
    Search {
        /// Keyword query across track, artist, and album.
        #[arg(long)]
        query: Option<String>,
        #[arg(long)]
        track_name: Option<String>,
        #[arg(long)]
        artist_name: Option<String>,
        #[arg(long)]
        album_name: Option<String>,
        /// Include plain/synced lyrics in search output.
        #[arg(long, default_value_t = false)]
        include_lyrics: bool,
        #[arg(long, default_value_t = false)]
        pretty: bool,
    },
    /// Get a LRCLIB lyrics record by id.
    Get {
        #[arg(long)]
        id: u64,
        /// Optional path to save synced lyrics as .lrc.
        #[arg(long)]
        out_lrc: Option<PathBuf>,
        #[arg(long, default_value_t = false)]
        pretty: bool,
    },
    /// Shift all timestamps in an LRC file.
    Shift {
        #[arg(long)]
        input: PathBuf,
        #[arg(long)]
        out: PathBuf,
        /// Positive values delay lyrics; negative values make them earlier.
        #[arg(long)]
        offset_ms: i64,
    },
    /// Export timestamped LRC lyrics as SRT, VTT, or normalized LRC.
    Export {
        #[arg(long)]
        input: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, value_enum, default_value_t = SubtitleFormatArg::Srt)]
        format: SubtitleFormatArg,
        /// Duration for the final cue when there is no next timestamp.
        #[arg(long, default_value_t = 3_000)]
        default_duration_ms: u64,
    },
    /// Cue plain lyric lines into a timestamped LRC file.
    Cue {
        /// Plain lyric text file, one line per lyric row.
        #[arg(long)]
        lyrics_file: PathBuf,
        #[arg(long)]
        out: PathBuf,
        /// Optional audio file to launch while interactively cueing.
        #[arg(long)]
        audio: Option<PathBuf>,
        /// Player command used with --audio.
        #[arg(long, default_value = "ffplay")]
        player: String,
        /// Non-interactive mode: place each line this many ms apart.
        #[arg(long)]
        interval_ms: Option<u64>,
    },
    /// Edit timestamped LRC lines interactively or with scripted operations.
    Edit {
        #[arg(long)]
        input: PathBuf,
        #[arg(long)]
        out: PathBuf,
        /// Set a line timestamp, e.g. 2=00:12.50. Repeatable.
        #[arg(long)]
        set_time: Vec<String>,
        /// Shift one line by milliseconds, e.g. 2=-250. Repeatable.
        #[arg(long)]
        shift_line: Vec<String>,
        /// Replace one line text, e.g. 2=New lyric text. Repeatable.
        #[arg(long)]
        set_text: Vec<String>,
        /// Delete one 1-based line index. Repeatable.
        #[arg(long)]
        delete: Vec<usize>,
        /// Insert a new line, e.g. 00:12.50=New lyric text. Repeatable.
        #[arg(long)]
        insert: Vec<String>,
    },
    /// Play timestamped LRC lines in the terminal.
    Karaoke {
        #[arg(long)]
        input: PathBuf,
        /// Optional audio file to launch while lyrics play.
        #[arg(long)]
        audio: Option<PathBuf>,
        /// Player command used with --audio.
        #[arg(long, default_value = "ffplay")]
        player: String,
        /// Shift displayed lyric timing by milliseconds.
        #[arg(long, default_value_t = 0)]
        offset_ms: i64,
        /// Append lines instead of clearing the terminal for each lyric.
        #[arg(long, default_value_t = false)]
        no_clear: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum MusicCommands {
    /// Identify a song using fpcalc + AcoustID.
    Identify {
        #[arg(long)]
        audio: PathBuf,
        /// AcoustID application API key. Defaults to ACOUSTID_API_KEY.
        #[arg(long)]
        api_key: Option<String>,
        /// Path to fpcalc binary from Chromaprint.
        #[arg(long, default_value = "fpcalc")]
        fpcalc_bin: String,
        #[arg(long, default_value_t = false)]
        pretty: bool,
    },
    /// Identify a song and fetch matching LRCLIB lyrics.
    Lyrics {
        #[arg(long)]
        audio: PathBuf,
        /// AcoustID application API key. Defaults to ACOUSTID_API_KEY.
        #[arg(long)]
        api_key: Option<String>,
        /// Path to fpcalc binary from Chromaprint.
        #[arg(long, default_value = "fpcalc")]
        fpcalc_bin: String,
        /// Optional path to save synced lyrics as .lrc.
        #[arg(long)]
        out_lrc: Option<PathBuf>,
        #[arg(long, default_value_t = false)]
        pretty: bool,
    },
    /// Identify a song and write recognized metadata into an audio file.
    Tag {
        #[arg(long)]
        audio: PathBuf,
        #[arg(long)]
        out: PathBuf,
        /// AcoustID application API key. Defaults to ACOUSTID_API_KEY.
        #[arg(long)]
        api_key: Option<String>,
        /// Path to fpcalc binary from Chromaprint.
        #[arg(long, default_value = "fpcalc")]
        fpcalc_bin: String,
        /// Search LRCLIB and embed synced/plain lyrics when available.
        #[arg(long, default_value_t = false)]
        include_lyrics: bool,
        /// Optional comment metadata.
        #[arg(long)]
        comment: Option<String>,
        #[arg(long, default_value_t = false)]
        pretty: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum MediaCommands {
    /// Convert a media file to another container/codec combination.
    Convert {
        #[arg(long)]
        input: PathBuf,
        #[arg(long)]
        out: PathBuf,
        /// Video codec passed to ffmpeg, e.g. copy, libx264, libx265.
        #[arg(long, default_value = "copy")]
        video_codec: String,
        /// Audio codec passed to ffmpeg, e.g. copy, aac, libopus.
        #[arg(long, default_value = "copy")]
        audio_codec: String,
        #[arg(long, default_value = "ffmpeg")]
        ffmpeg_bin: String,
    },
    /// Mux existing audio and/or visual files into one output container.
    Mux {
        #[arg(long)]
        audio: Option<PathBuf>,
        #[arg(long)]
        visual: Option<PathBuf>,
        #[arg(long)]
        out: PathBuf,
    },
    /// Add subtitles to a video as a soft track or burned-in overlay.
    Subtitles {
        #[arg(long)]
        input: PathBuf,
        #[arg(long)]
        subtitles: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, value_enum, default_value_t = SubtitleMuxModeArg::Soft)]
        mode: SubtitleMuxModeArg,
        /// Video codec for hard burn mode.
        #[arg(long, default_value = "libx264")]
        burn_video_codec: String,
        /// Audio codec for hard burn mode.
        #[arg(long, default_value = "copy")]
        audio_codec: String,
        #[arg(long, default_value = "ffmpeg")]
        ffmpeg_bin: String,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum SubtitleMuxModeArg {
    Soft,
    Burn,
}

#[derive(Subcommand, Debug)]
pub enum DaemonCommands {
    /// Run daemon events from text, files, or audio ASR.
    Run {
        /// Text event source. Repeat for multiple events.
        #[arg(long)]
        text: Vec<String>,
        /// Read one text event per non-empty line from a UTF-8 file.
        #[arg(long)]
        text_file: Option<PathBuf>,
        /// Audio files to transcribe and emit as events.
        #[arg(long)]
        audio: Vec<PathBuf>,
        #[arg(long, default_value = "vibevoice")]
        asr_provider: String,
        #[arg(long)]
        vibevoice_dir: Option<PathBuf>,
        #[arg(long, default_value = "microsoft/VibeVoice-ASR")]
        model_path: String,
        #[arg(long, default_value = "python")]
        python_bin: String,
        #[arg(long, default_value = "whisper-1")]
        openai_model: String,
        #[arg(long, default_value = "auto")]
        source_lang: String,
        #[arg(long, default_value = "zh")]
        target_lang: String,
        #[arg(long, default_value = "passthrough")]
        translator_provider: String,
        #[arg(long, default_value_t = false)]
        no_translate: bool,
        #[arg(long, default_value_t = 800)]
        interval_ms: u64,
        /// Maximum number of events to emit after sources are collected.
        #[arg(long)]
        count: Option<u32>,
        /// Optional JSON output path for collected transcript events.
        #[arg(long)]
        event_out: Option<PathBuf>,
    },
    /// Serve daemon events over TCP JSON lines for overlay clients.
    Serve {
        /// Text event source. Repeat for multiple events.
        #[arg(long)]
        text: Vec<String>,
        /// Read one text event per non-empty line from a UTF-8 file.
        #[arg(long)]
        text_file: Option<PathBuf>,
        /// Audio files to transcribe and emit as events.
        #[arg(long)]
        audio: Vec<PathBuf>,
        #[arg(long, default_value = "vibevoice")]
        asr_provider: String,
        #[arg(long)]
        vibevoice_dir: Option<PathBuf>,
        #[arg(long, default_value = "microsoft/VibeVoice-ASR")]
        model_path: String,
        #[arg(long, default_value = "python")]
        python_bin: String,
        #[arg(long, default_value = "whisper-1")]
        openai_model: String,
        #[arg(long, default_value = "127.0.0.1")]
        host: String,
        #[arg(long, default_value_t = 7878)]
        port: u16,
        #[arg(long, default_value = "auto")]
        source_lang: String,
        #[arg(long, default_value = "zh")]
        target_lang: String,
        #[arg(long, default_value = "passthrough")]
        translator_provider: String,
        #[arg(long, default_value_t = false)]
        no_translate: bool,
        #[arg(long, default_value_t = 1000)]
        interval_ms: u64,
    },
    /// Capture live system audio in chunks and emit ASR transcript events.
    Live {
        /// Seconds per capture chunk before ASR is invoked.
        #[arg(long, default_value_t = 8)]
        chunk_seconds: u32,
        /// Maximum chunks to capture; omit to run until interrupted.
        #[arg(long)]
        count: Option<u32>,
        #[arg(long, default_value = "vibevoice")]
        asr_provider: String,
        #[arg(long)]
        vibevoice_dir: Option<PathBuf>,
        #[arg(long, default_value = "microsoft/VibeVoice-ASR")]
        model_path: String,
        #[arg(long, default_value = "python")]
        python_bin: String,
        #[arg(long, default_value = "whisper-1")]
        openai_model: String,
        #[arg(long, default_value = "auto")]
        source_lang: String,
        #[arg(long, default_value = "zh")]
        target_lang: String,
        #[arg(long, default_value = "passthrough")]
        translator_provider: String,
        #[arg(long, default_value_t = false)]
        no_translate: bool,
        /// Optional target sample rate.
        #[arg(long)]
        sample_rate: Option<u32>,
        /// Optional target channel count.
        #[arg(long)]
        channels: Option<u16>,
        /// Platform input hint (macOS e.g. :0, Linux monitor source, Windows endpoint name).
        #[arg(long)]
        input_device: Option<String>,
        /// Disable loopback-first auto selection.
        #[arg(long, default_value_t = false)]
        no_prefer_loopback: bool,
        /// Optional JSON output path for live transcript events, refreshed after each chunk.
        #[arg(long)]
        event_out: Option<PathBuf>,
    },
}

#[derive(Subcommand, Debug)]
pub enum ScheduleCommands {
    /// Run a Lyricwave command after a delay, optionally repeated.
    Command {
        /// Wait this many seconds before the first run.
        #[arg(long, default_value_t = 0)]
        delay_seconds: u64,
        /// Local wall-clock time for the first run, formatted HH:MM or HH:MM:SS.
        #[arg(long)]
        at: Option<String>,
        /// Wait this many seconds between repeated runs.
        #[arg(long)]
        every_seconds: Option<u64>,
        /// Maximum number of runs; defaults to 1 unless --every-seconds is set.
        #[arg(long)]
        count: Option<u32>,
        /// Arguments for the nested lyricwave command, written after `--`.
        #[arg(required = true, trailing_var_arg = true)]
        command: Vec<String>,
    },
}

#[derive(Subcommand, Debug)]
pub enum VisualCommands {
    /// List visual backend catalog
    Backends,
    /// List available displays
    Displays,
    /// Capture system visual output (display stream) to a file.
    System {
        /// Output file path (recommended extension: .mp4 / .mkv / image stream container)
        #[arg(long)]
        out: PathBuf,
        /// Capture duration in seconds. Omit for manual stop.
        #[arg(long)]
        seconds: Option<u32>,
        /// Target frames per second.
        #[arg(long)]
        fps: Option<u32>,
        /// Optional display hint.
        #[arg(long)]
        display: Option<String>,
    },
    /// Capture selected app visual output, using display fallback until native app/window routing exists.
    App {
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        seconds: Option<u32>,
        #[arg(long)]
        fps: Option<u32>,
        #[arg(long)]
        pid: Vec<u32>,
        #[arg(long)]
        name: Vec<String>,
    },
    /// List active visual processes that backend can detect.
    AppsList,
    /// Capture multiple app visuals to independent files.
    AppsSplit {
        #[arg(long)]
        out_dir: PathBuf,
        #[arg(long)]
        seconds: u32,
        #[arg(long)]
        fps: Option<u32>,
        #[arg(long)]
        pid: Vec<u32>,
        #[arg(long)]
        name: Vec<String>,
        #[arg(long, default_value_t = false)]
        all_active: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum RecordCommands {
    /// Compose system audio + system visual in one session.
    System {
        /// Optional audio output wav file path.
        #[arg(long)]
        audio_out: Option<PathBuf>,
        /// Optional visual output file path.
        #[arg(long = "visual-out")]
        visual_out: Option<PathBuf>,
        /// Optional muxed A/V output path. Requires both --audio-out and --visual-out.
        #[arg(long = "mux-out")]
        mux_out: Option<PathBuf>,
        /// Duration in seconds. Omit for manual stop.
        #[arg(long)]
        seconds: Option<u32>,
        /// Audio sample rate.
        #[arg(long)]
        sample_rate: Option<u32>,
        /// Audio channel count.
        #[arg(long)]
        channels: Option<u16>,
        /// Optional audio input hint.
        #[arg(long)]
        input_device: Option<String>,
        /// Disable loopback-first auto selection for audio.
        #[arg(long, default_value_t = false)]
        no_prefer_loopback: bool,
        /// Visual target fps.
        #[arg(long)]
        fps: Option<u32>,
        /// Optional display hint for visual capture.
        #[arg(long)]
        display: Option<String>,
    },
    /// Compose selected app audio + selected app visual in one session.
    App {
        #[arg(long)]
        audio_out: Option<PathBuf>,
        #[arg(long = "visual-out")]
        visual_out: Option<PathBuf>,
        /// Optional muxed A/V output path. Requires both --audio-out and --visual-out.
        #[arg(long = "mux-out")]
        mux_out: Option<PathBuf>,
        #[arg(long)]
        seconds: Option<u32>,
        #[arg(long)]
        sample_rate: Option<u32>,
        #[arg(long)]
        channels: Option<u16>,
        #[arg(long)]
        fps: Option<u32>,
        #[arg(long)]
        pid: Vec<u32>,
        #[arg(long)]
        name: Vec<String>,
    },
    /// Compose selected app audio/visual into independent per-process files.
    AppsSplit {
        #[arg(long)]
        out_dir: PathBuf,
        #[arg(long)]
        seconds: u32,
        #[arg(long)]
        sample_rate: Option<u32>,
        #[arg(long)]
        channels: Option<u16>,
        #[arg(long)]
        fps: Option<u32>,
        #[arg(long)]
        pid: Vec<u32>,
        #[arg(long)]
        name: Vec<String>,
        #[arg(long, default_value_t = false)]
        all_active: bool,
        #[arg(long, default_value_t = false)]
        no_audio: bool,
        #[arg(long, default_value_t = false)]
        no_visual: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum ServerCommands {
    /// Run a local JSON HTTP API.
    Run {
        #[arg(long, default_value = "127.0.0.1")]
        host: String,
        #[arg(long, default_value_t = 8787)]
        port: u16,
        /// Optional Bearer token for all API routes except /health. Defaults to LYRICWAVE_API_TOKEN.
        #[arg(long)]
        auth_token: Option<String>,
        /// PEM certificate file for HTTPS.
        #[arg(long)]
        tls_cert: Option<PathBuf>,
        /// PEM private key file for HTTPS.
        #[arg(long)]
        tls_key: Option<PathBuf>,
    },
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum FileFormatArg {
    Wav,
    Flac,
    PcmS16Le,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum SubtitleFormatArg {
    Srt,
    Vtt,
    Lrc,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum SubtitleTextArg {
    Source,
    Translation,
    Both,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum LogLevelArg {
    Error,
    Warn,
    Info,
    Debug,
    Trace,
}

impl LogLevelArg {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warn",
            Self::Info => "info",
            Self::Debug => "debug",
            Self::Trace => "trace",
        }
    }
}

impl From<FileFormatArg> for CaptureFormat {
    fn from(value: FileFormatArg) -> Self {
        match value {
            FileFormatArg::Wav => CaptureFormat::Wav,
            FileFormatArg::Flac => CaptureFormat::Flac,
            FileFormatArg::PcmS16Le => CaptureFormat::PcmS16Le,
        }
    }
}

impl From<SubtitleFormatArg> for SubtitleFormat {
    fn from(value: SubtitleFormatArg) -> Self {
        match value {
            SubtitleFormatArg::Srt => SubtitleFormat::Srt,
            SubtitleFormatArg::Vtt => SubtitleFormat::Vtt,
            SubtitleFormatArg::Lrc => SubtitleFormat::Lrc,
        }
    }
}

impl From<SubtitleTextArg> for SubtitleText {
    fn from(value: SubtitleTextArg) -> Self {
        match value {
            SubtitleTextArg::Source => SubtitleText::Source,
            SubtitleTextArg::Translation => SubtitleText::Translation,
            SubtitleTextArg::Both => SubtitleText::Both,
        }
    }
}
