mod cli;
mod commands;
mod config;

use anyhow::{Context, Result};
use clap::Parser;
use log::{debug, info};
use lyricwave_core::audio::build_audio_backend;

use crate::cli::{
    AiCommands, AudioCommands, BackendCommands, CaptureCommands, Cli, Commands, DaemonCommands,
    DeviceCommands, LyricsCommands, MediaCommands, MusicCommands, PipelineCommands, PluginCommands,
    ProviderCommands, RecordCommands, ScheduleCommands, ServerCommands, VisualCommands,
};
use crate::config::ResolvedConfig;

fn main() {
    if let Err(err) = run() {
        eprintln!("{}", humanize_error(&err));
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    init_logger(cli.log_level.as_str());
    let cfg = ResolvedConfig::load(cli.config.as_deref(), &cli.profile)?;
    if let Some(path) = &cfg.source_path {
        info!(
            "using profile '{}' from {}",
            cfg.profile_name,
            path.display()
        );
    } else {
        info!("using built-in defaults (no config file)");
    }
    debug!("effective profile values: {:?}", cfg.values);

    match cli.command {
        Commands::Ai { command } => match command {
            AiCommands::Text {
                text,
                input_file,
                out,
                task,
                target_lang,
                prompt,
                model,
                max_output_tokens,
            } => commands::ai::text(
                text,
                input_file,
                out,
                task,
                target_lang,
                prompt,
                model,
                max_output_tokens,
            )?,
        },
        Commands::Audio { command } => match command {
            AudioCommands::Process {
                input,
                out,
                normalize,
                target_dbfs,
                trim_silence,
                silence_threshold_dbfs,
                padding_ms,
            } => commands::audio::process(
                input,
                out,
                normalize,
                target_dbfs,
                trim_silence,
                silence_threshold_dbfs,
                padding_ms,
            )?,
            AudioCommands::Tag {
                input,
                out,
                title,
                artist,
                album,
                comment,
                lyrics_file,
            } => commands::audio::tag(input, out, title, artist, album, comment, lyrics_file)?,
        },
        Commands::Backends { command } => match command {
            BackendCommands::List => commands::backends::list(),
        },
        Commands::Providers { command } => match command {
            ProviderCommands::List => commands::providers::list(),
        },
        Commands::Plugin { command } => match command {
            PluginCommands::Init {
                dir,
                id,
                name,
                command_id,
                force,
            } => commands::plugin::init(dir, id, name, command_id, force)?,
            PluginCommands::List { plugin_dir } => commands::plugin::list(plugin_dir)?,
            PluginCommands::Run {
                plugin_dir,
                plugin,
                command,
                timeout_seconds,
                args,
            } => commands::plugin::run(plugin_dir, plugin, command, timeout_seconds, args)?,
        },
        Commands::Devices { command } => {
            let backend = build_backend(&cli.audio_backend)?;
            match command {
                DeviceCommands::List => commands::devices::list(backend.as_ref())?,
            }
        }
        Commands::Capture { command } => {
            let backend = build_backend(&cli.audio_backend)?;
            match command {
                CaptureCommands::System {
                    out,
                    stdout,
                    seconds,
                    sample_rate,
                    channels,
                    format,
                    input_device,
                    no_prefer_loopback,
                } => {
                    let report = commands::capture::system(
                        backend.as_ref(),
                        out,
                        stdout,
                        seconds,
                        sample_rate.or(cfg.values.sample_rate),
                        channels.or(cfg.values.channels),
                        format.into(),
                        input_device,
                        !no_prefer_loopback,
                    )?;
                    eprintln!(
                        "captured {} samples @ {}Hz ({} channels), input='{}', reason={}",
                        report.captured_samples,
                        report.sample_rate,
                        report.channels,
                        report.selected_input_device.name,
                        report.selection_reason
                    );
                }
                CaptureCommands::App {
                    out,
                    seconds,
                    sample_rate,
                    channels,
                    format,
                    pid,
                    name,
                } => {
                    let report = commands::capture::app(
                        backend.as_ref(),
                        out,
                        seconds,
                        sample_rate.or(cfg.values.sample_rate),
                        channels.or(cfg.values.channels),
                        format.into(),
                        pid,
                        name,
                    )?;
                    eprintln!(
                        "captured {} samples @ {}Hz ({} channels), matched={}",
                        report.captured_samples,
                        report.sample_rate,
                        report.channels,
                        report.matched_processes.join("; ")
                    );
                }
                CaptureCommands::AppsList => {
                    commands::capture::apps_list(backend.as_ref())?;
                }
                CaptureCommands::AppsSplit {
                    out_dir,
                    seconds,
                    sample_rate,
                    channels,
                    format,
                    pid,
                    name,
                    all_active,
                    mix_out,
                } => {
                    commands::capture::apps_split(
                        backend.as_ref(),
                        out_dir,
                        seconds,
                        sample_rate.or(cfg.values.sample_rate),
                        channels.or(cfg.values.channels),
                        format.into(),
                        pid,
                        name,
                        all_active,
                        mix_out,
                    )?;
                }
            }
        }
        Commands::Pipeline { command } => match command {
            PipelineCommands::Demo {
                text,
                source_lang,
                target_lang,
                asr_provider,
                translator_provider,
            } => commands::pipeline::demo(
                &text,
                cfg.values.source_lang.as_deref().unwrap_or(&source_lang),
                cfg.values.target_lang.as_deref().unwrap_or(&target_lang),
                cfg.values.asr_provider.as_deref().unwrap_or(&asr_provider),
                cfg.values
                    .translator_provider
                    .as_deref()
                    .unwrap_or(&translator_provider),
            )?,
            PipelineCommands::AsrFile {
                audio,
                asr_provider,
                vibevoice_dir,
                model_path,
                python_bin,
                openai_model,
                source_lang,
                target_lang,
                translator_provider,
                no_translate,
                subtitle_out,
                subtitle_format,
                subtitle_text,
                event_out,
            } => commands::pipeline::asr_file(
                &audio,
                cfg.values.asr_provider.as_deref().unwrap_or(&asr_provider),
                vibevoice_dir.as_ref().or(cfg.values.vibevoice_dir.as_ref()),
                cfg.values.model_path.as_deref().unwrap_or(&model_path),
                cfg.values.python_bin.as_deref().unwrap_or(&python_bin),
                &openai_model,
                cfg.values.source_lang.as_deref().unwrap_or(&source_lang),
                cfg.values.target_lang.as_deref().unwrap_or(&target_lang),
                cfg.values
                    .translator_provider
                    .as_deref()
                    .unwrap_or(&translator_provider),
                no_translate,
                subtitle_out.as_ref(),
                subtitle_format.into(),
                subtitle_text.into(),
                event_out.as_ref(),
            )?,
            PipelineCommands::RunOnce {
                seconds,
                audio_out,
                keep_temp_audio,
                preprocess_audio,
                preprocess_target_dbfs,
                preprocess_silence_threshold_dbfs,
                asr_provider,
                vibevoice_dir,
                model_path,
                python_bin,
                openai_model,
                source_lang,
                target_lang,
                translator_provider,
                no_translate,
                input_device,
                no_prefer_loopback,
                sample_rate,
                channels,
                subtitle_out,
                subtitle_format,
                subtitle_text,
                event_out,
            } => {
                let backend = build_backend(&cli.audio_backend)?;
                commands::pipeline::run_once(
                    backend.as_ref(),
                    seconds,
                    audio_out.as_ref(),
                    keep_temp_audio,
                    preprocess_audio,
                    preprocess_target_dbfs,
                    preprocess_silence_threshold_dbfs,
                    cfg.values.asr_provider.as_deref().unwrap_or(&asr_provider),
                    vibevoice_dir.as_ref().or(cfg.values.vibevoice_dir.as_ref()),
                    cfg.values.model_path.as_deref().unwrap_or(&model_path),
                    cfg.values.python_bin.as_deref().unwrap_or(&python_bin),
                    &openai_model,
                    cfg.values.source_lang.as_deref().unwrap_or(&source_lang),
                    cfg.values.target_lang.as_deref().unwrap_or(&target_lang),
                    cfg.values
                        .translator_provider
                        .as_deref()
                        .unwrap_or(&translator_provider),
                    no_translate,
                    input_device,
                    !no_prefer_loopback,
                    sample_rate.or(cfg.values.sample_rate),
                    channels.or(cfg.values.channels),
                    subtitle_out.as_ref(),
                    subtitle_format.into(),
                    subtitle_text.into(),
                    event_out.as_ref(),
                )?
            }
            PipelineCommands::EventsToSubtitles {
                events,
                out,
                subtitle_format,
                subtitle_text,
            } => commands::pipeline::events_to_subtitles(
                &events,
                &out,
                subtitle_format.into(),
                subtitle_text.into(),
            )?,
        },
        Commands::Lyrics { command } => match command {
            LyricsCommands::Search {
                query,
                track_name,
                artist_name,
                album_name,
                include_lyrics,
                pretty,
            } => commands::lyrics::search(
                query,
                track_name,
                artist_name,
                album_name,
                include_lyrics,
                pretty,
            )?,
            LyricsCommands::Get {
                id,
                out_lrc,
                pretty,
            } => commands::lyrics::get(id, out_lrc, pretty)?,
            LyricsCommands::Shift {
                input,
                out,
                offset_ms,
            } => commands::lyrics::shift(input, out, offset_ms)?,
            LyricsCommands::Export {
                input,
                out,
                format,
                default_duration_ms,
            } => commands::lyrics::export(input, out, format.into(), default_duration_ms)?,
            LyricsCommands::Cue {
                lyrics_file,
                out,
                audio,
                player,
                interval_ms,
            } => commands::lyrics::cue(lyrics_file, out, audio, player, interval_ms)?,
            LyricsCommands::Edit {
                input,
                out,
                set_time,
                shift_line,
                set_text,
                delete,
                insert,
            } => {
                commands::lyrics::edit(input, out, set_time, shift_line, set_text, delete, insert)?
            }
            LyricsCommands::Karaoke {
                input,
                audio,
                player,
                offset_ms,
                no_clear,
            } => commands::lyrics::karaoke(input, audio, player, offset_ms, no_clear)?,
        },
        Commands::Music { command } => match command {
            MusicCommands::Identify {
                audio,
                api_key,
                fpcalc_bin,
                pretty,
            } => commands::music::identify(audio, api_key, fpcalc_bin, pretty)?,
            MusicCommands::Lyrics {
                audio,
                api_key,
                fpcalc_bin,
                out_lrc,
                pretty,
            } => commands::music::lyrics(audio, api_key, fpcalc_bin, out_lrc, pretty)?,
            MusicCommands::Tag {
                audio,
                out,
                api_key,
                fpcalc_bin,
                include_lyrics,
                comment,
                pretty,
            } => commands::music::tag(
                audio,
                out,
                api_key,
                fpcalc_bin,
                include_lyrics,
                comment,
                pretty,
            )?,
        },
        Commands::Media { command } => match command {
            MediaCommands::Convert {
                input,
                out,
                video_codec,
                audio_codec,
                ffmpeg_bin,
            } => commands::media::convert(ffmpeg_bin, input, out, video_codec, audio_codec)?,
            MediaCommands::Mux { audio, visual, out } => commands::media::mux(audio, visual, out)?,
            MediaCommands::Subtitles {
                input,
                subtitles,
                out,
                mode,
                burn_video_codec,
                audio_codec,
                ffmpeg_bin,
            } => commands::media::subtitles(
                ffmpeg_bin,
                input,
                subtitles,
                out,
                mode,
                burn_video_codec,
                audio_codec,
            )?,
        },
        Commands::Daemon { command } => match command {
            DaemonCommands::Run {
                text,
                text_file,
                audio,
                asr_provider,
                vibevoice_dir,
                model_path,
                python_bin,
                openai_model,
                source_lang,
                target_lang,
                translator_provider,
                no_translate,
                interval_ms,
                count,
                event_out,
            } => commands::daemon::run(
                text,
                text_file.as_ref(),
                audio,
                cfg.values.asr_provider.as_deref().unwrap_or(&asr_provider),
                vibevoice_dir.as_ref().or(cfg.values.vibevoice_dir.as_ref()),
                cfg.values.model_path.as_deref().unwrap_or(&model_path),
                cfg.values.python_bin.as_deref().unwrap_or(&python_bin),
                &openai_model,
                cfg.values.source_lang.as_deref().unwrap_or(&source_lang),
                cfg.values.target_lang.as_deref().unwrap_or(&target_lang),
                cfg.values
                    .translator_provider
                    .as_deref()
                    .unwrap_or(&translator_provider),
                no_translate,
                interval_ms,
                count,
                event_out.as_ref(),
            )?,
            DaemonCommands::Serve {
                text,
                text_file,
                audio,
                asr_provider,
                vibevoice_dir,
                model_path,
                python_bin,
                openai_model,
                host,
                port,
                source_lang,
                target_lang,
                translator_provider,
                no_translate,
                interval_ms,
            } => {
                let rt =
                    tokio::runtime::Runtime::new().context("failed to create tokio runtime")?;
                rt.block_on(commands::daemon::serve(
                    text,
                    text_file.as_ref(),
                    audio,
                    cfg.values.asr_provider.as_deref().unwrap_or(&asr_provider),
                    vibevoice_dir.as_ref().or(cfg.values.vibevoice_dir.as_ref()),
                    cfg.values.model_path.as_deref().unwrap_or(&model_path),
                    cfg.values.python_bin.as_deref().unwrap_or(&python_bin),
                    &openai_model,
                    &host,
                    port,
                    cfg.values.source_lang.as_deref().unwrap_or(&source_lang),
                    cfg.values.target_lang.as_deref().unwrap_or(&target_lang),
                    cfg.values
                        .translator_provider
                        .as_deref()
                        .unwrap_or(&translator_provider),
                    no_translate,
                    interval_ms,
                ))?;
            }
            DaemonCommands::Live {
                chunk_seconds,
                count,
                asr_provider,
                vibevoice_dir,
                model_path,
                python_bin,
                openai_model,
                source_lang,
                target_lang,
                translator_provider,
                no_translate,
                sample_rate,
                channels,
                input_device,
                no_prefer_loopback,
                event_out,
            } => commands::daemon::live(
                &cli.audio_backend,
                chunk_seconds,
                count,
                cfg.values.asr_provider.as_deref().unwrap_or(&asr_provider),
                vibevoice_dir.as_ref().or(cfg.values.vibevoice_dir.as_ref()),
                cfg.values.model_path.as_deref().unwrap_or(&model_path),
                cfg.values.python_bin.as_deref().unwrap_or(&python_bin),
                &openai_model,
                cfg.values.source_lang.as_deref().unwrap_or(&source_lang),
                cfg.values.target_lang.as_deref().unwrap_or(&target_lang),
                cfg.values
                    .translator_provider
                    .as_deref()
                    .unwrap_or(&translator_provider),
                no_translate,
                sample_rate.or(cfg.values.sample_rate),
                channels.or(cfg.values.channels),
                input_device,
                !no_prefer_loopback,
                event_out.as_ref(),
            )?,
        },
        Commands::Visual { command } => match command {
            VisualCommands::Backends => commands::visual::list_backends(),
            VisualCommands::Displays => {
                let backend = commands::visual::build_backend(&cli.visual_backend)?;
                commands::visual::list_displays(backend.as_ref())?;
            }
            VisualCommands::System {
                out,
                seconds,
                fps,
                display,
            } => {
                let backend = commands::visual::build_backend(&cli.visual_backend)?;
                commands::visual::system(
                    backend.as_ref(),
                    out,
                    seconds,
                    fps.or(cfg.values.fps),
                    display,
                )?;
            }
            VisualCommands::App {
                out,
                seconds,
                fps,
                pid,
                name,
            } => {
                let backend = commands::visual::build_backend(&cli.visual_backend)?;
                commands::visual::app(
                    backend.as_ref(),
                    out,
                    seconds,
                    fps.or(cfg.values.fps),
                    pid,
                    name,
                )?;
            }
            VisualCommands::AppsList => {
                let backend = commands::visual::build_backend(&cli.visual_backend)?;
                commands::visual::apps_list(backend.as_ref())?;
            }
            VisualCommands::AppsSplit {
                out_dir,
                seconds,
                fps,
                pid,
                name,
                all_active,
            } => {
                let backend = commands::visual::build_backend(&cli.visual_backend)?;
                commands::visual::apps_split(
                    backend.as_ref(),
                    out_dir,
                    seconds,
                    fps.or(cfg.values.fps),
                    pid,
                    name,
                    all_active,
                )?;
            }
        },
        Commands::Record { command } => match command {
            RecordCommands::System {
                audio_out,
                visual_out,
                mux_out,
                seconds,
                sample_rate,
                channels,
                input_device,
                no_prefer_loopback,
                fps,
                display,
            } => commands::record::run(
                &cli.audio_backend,
                &cli.visual_backend,
                audio_out,
                visual_out,
                mux_out,
                seconds,
                sample_rate.or(cfg.values.sample_rate),
                channels.or(cfg.values.channels),
                input_device,
                no_prefer_loopback,
                fps.or(cfg.values.fps),
                display,
            )?,
            RecordCommands::App {
                audio_out,
                visual_out,
                mux_out,
                seconds,
                sample_rate,
                channels,
                fps,
                pid,
                name,
            } => commands::record::run_app(
                &cli.audio_backend,
                &cli.visual_backend,
                audio_out,
                visual_out,
                mux_out,
                seconds,
                sample_rate.or(cfg.values.sample_rate),
                channels.or(cfg.values.channels),
                fps.or(cfg.values.fps),
                pid,
                name,
            )?,
            RecordCommands::AppsSplit {
                out_dir,
                seconds,
                sample_rate,
                channels,
                fps,
                pid,
                name,
                all_active,
                no_audio,
                no_visual,
            } => commands::record::run_apps_split(
                &cli.audio_backend,
                &cli.visual_backend,
                out_dir,
                seconds,
                sample_rate.or(cfg.values.sample_rate),
                channels.or(cfg.values.channels),
                fps.or(cfg.values.fps),
                pid,
                name,
                all_active,
                no_audio,
                no_visual,
            )?,
        },
        Commands::Server { command } => match command {
            ServerCommands::Run {
                host,
                port,
                auth_token,
                tls_cert,
                tls_key,
            } => {
                let rt =
                    tokio::runtime::Runtime::new().context("failed to create tokio runtime")?;
                rt.block_on(commands::server::run(
                    &host, port, auth_token, tls_cert, tls_key,
                ))?;
            }
        },
        Commands::Schedule { command } => match command {
            ScheduleCommands::Command {
                delay_seconds,
                at,
                every_seconds,
                count,
                command,
            } => commands::schedule::command(delay_seconds, at, every_seconds, count, command)?,
        },
    }

    Ok(())
}

fn init_logger(level: &str) {
    let env = env_logger::Env::default().default_filter_or(level);
    let _ = env_logger::Builder::from_env(env).is_test(false).try_init();
}

fn humanize_error(err: &anyhow::Error) -> String {
    let text = format!("{err:#}");
    if text.contains("NotImplemented") || text.contains("feature not yet implemented") {
        return format!(
            "This feature is not implemented on your current backend/OS yet.\nDetails: {text}\nHint: try system-level capture first (capture/visual/record system)."
        );
    }
    if text.contains("Screen Recording") || text.contains("SCStreamErrorDomain") {
        return format!(
            "Permission issue: please grant Screen Recording permission to your terminal/host app, then retry.\nDetails: {text}"
        );
    }
    format!("Error: {text}")
}

fn build_backend(backend_id: &str) -> Result<Box<dyn lyricwave_core::audio::AudioBackend>> {
    build_audio_backend(backend_id)
        .map_err(anyhow::Error::msg)
        .with_context(|| format!("failed to initialize audio backend '{backend_id}'"))
}
