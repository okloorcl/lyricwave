use std::env;
use std::path::PathBuf;

use crate::pipeline::{AsrEngine, AsrFileEngine, Translator};

use super::deepgram_file_asr::DeepgramFileAsrProvider;
use super::deepl_translator::DeepLTranslatorProvider;
use super::libretranslate_translator::LibreTranslateProvider;
use super::mock_asr::MockAsrProvider;
use super::mock_file_asr::MockFileAsrProvider;
use super::mock_translator::MockTranslatorProvider;
use super::openai_file_asr::OpenAiFileAsrProvider;
use super::passthrough_translator::PassthroughTranslatorProvider;
use super::types::{ProviderDescriptor, ProviderMode};
use super::vibevoice_file_asr::VibeVoiceFileAsrProvider;

pub struct FileAsrBuildContext {
    pub python_bin: String,
    pub vibevoice_dir: Option<PathBuf>,
    pub model_path: String,
    pub openai_api_key: Option<String>,
    pub openai_base_url: Option<String>,
    pub openai_model: String,
    pub deepgram_api_key: Option<String>,
    pub deepgram_base_url: Option<String>,
    pub deepgram_model: String,
    pub groq_api_key: Option<String>,
    pub groq_base_url: Option<String>,
    pub groq_model: String,
}

impl FileAsrBuildContext {
    pub fn from_env(
        python_bin: &str,
        vibevoice_dir: Option<PathBuf>,
        model_path: &str,
        openai_model: &str,
    ) -> Self {
        Self {
            python_bin: python_bin.to_string(),
            vibevoice_dir,
            model_path: model_path.to_string(),
            openai_api_key: env::var("OPENAI_API_KEY").ok(),
            openai_base_url: env::var("OPENAI_BASE_URL").ok(),
            openai_model: env::var("OPENAI_TRANSCRIBE_MODEL")
                .ok()
                .unwrap_or_else(|| openai_model.to_string()),
            deepgram_api_key: env::var("DEEPGRAM_API_KEY").ok(),
            deepgram_base_url: env::var("DEEPGRAM_BASE_URL").ok(),
            deepgram_model: env::var("DEEPGRAM_MODEL")
                .ok()
                .unwrap_or_else(|| "nova-3".to_string()),
            groq_api_key: env::var("GROQ_API_KEY").ok(),
            groq_base_url: env::var("GROQ_BASE_URL").ok(),
            groq_model: env::var("GROQ_MODEL")
                .ok()
                .unwrap_or_else(|| "whisper-large-v3-turbo".to_string()),
        }
    }
}

pub struct TranslatorBuildContext {
    pub deepl_api_key: Option<String>,
    pub deepl_base_url: Option<String>,
    pub libretranslate_base_url: Option<String>,
    pub libretranslate_api_key: Option<String>,
}

impl TranslatorBuildContext {
    pub fn from_env() -> Self {
        Self {
            deepl_api_key: env::var("DEEPL_API_KEY").ok(),
            deepl_base_url: env::var("DEEPL_BASE_URL").ok(),
            libretranslate_base_url: env::var("LIBRETRANSLATE_BASE_URL").ok(),
            libretranslate_api_key: env::var("LIBRETRANSLATE_API_KEY").ok(),
        }
    }
}

pub fn asr_text_providers() -> Vec<ProviderDescriptor> {
    vec![ProviderDescriptor {
        id: "mock",
        capability: "text->text",
        mode: ProviderMode::LocalOffline,
        requires_setup: false,
        note: "Built-in testing provider.",
    }]
}

pub fn asr_file_providers() -> Vec<ProviderDescriptor> {
    vec![
        ProviderDescriptor {
            id: "mock",
            capability: "audio-file->text",
            mode: ProviderMode::LocalOffline,
            requires_setup: false,
            note: "Built-in file ASR testing provider. Reads .txt input or returns a deterministic filename transcript.",
        },
        ProviderDescriptor {
            id: "vibevoice",
            capability: "audio-file->text",
            mode: ProviderMode::LocalOffline,
            requires_setup: true,
            note: "External microsoft/VibeVoice checkout and model environment required.",
        },
        ProviderDescriptor {
            id: "openai",
            capability: "audio-file->text",
            mode: ProviderMode::OnlineApi,
            requires_setup: true,
            note: "OpenAI audio transcription API (requires OPENAI_API_KEY).",
        },
        ProviderDescriptor {
            id: "deepgram",
            capability: "audio-file->text",
            mode: ProviderMode::OnlineApi,
            requires_setup: true,
            note: "Deepgram prerecorded speech-to-text API (requires DEEPGRAM_API_KEY).",
        },
        ProviderDescriptor {
            id: "groq",
            capability: "audio-file->text",
            mode: ProviderMode::OnlineApi,
            requires_setup: true,
            note: "Groq OpenAI-compatible speech-to-text API (requires GROQ_API_KEY).",
        },
    ]
}

pub fn translator_providers() -> Vec<ProviderDescriptor> {
    vec![
        ProviderDescriptor {
            id: "mock",
            capability: "text->text",
            mode: ProviderMode::LocalOffline,
            requires_setup: false,
            note: "Built-in testing translator.",
        },
        ProviderDescriptor {
            id: "passthrough",
            capability: "text->text",
            mode: ProviderMode::LocalOffline,
            requires_setup: false,
            note: "Returns source text without translation.",
        },
        ProviderDescriptor {
            id: "deepl",
            capability: "text->text",
            mode: ProviderMode::OnlineApi,
            requires_setup: true,
            note: "DeepL API translation (requires DEEPL_API_KEY).",
        },
        ProviderDescriptor {
            id: "libretranslate",
            capability: "text->text",
            mode: ProviderMode::OnlineApi,
            requires_setup: false,
            note: "LibreTranslate HTTP translation (self-hosted recommended).",
        },
    ]
}

pub fn build_text_asr(provider_id: &str) -> Result<Box<dyn AsrEngine>, String> {
    match provider_id {
        "mock" => Ok(Box::new(MockAsrProvider)),
        _ => Err(format!("unknown text ASR provider: {provider_id}")),
    }
}

pub fn build_translator(
    provider_id: &str,
    ctx: TranslatorBuildContext,
) -> Result<Box<dyn Translator>, String> {
    match provider_id {
        "mock" => Ok(Box::new(MockTranslatorProvider)),
        "passthrough" => Ok(Box::new(PassthroughTranslatorProvider)),
        "deepl" => {
            let api_key = ctx
                .deepl_api_key
                .ok_or_else(|| "missing DEEPL_API_KEY for deepl provider".to_string())?;
            let base_url = ctx
                .deepl_base_url
                .unwrap_or_else(|| "https://api-free.deepl.com".to_string());
            Ok(Box::new(DeepLTranslatorProvider { api_key, base_url }))
        }
        "libretranslate" => {
            let base_url = ctx
                .libretranslate_base_url
                .unwrap_or_else(|| "http://127.0.0.1:5000".to_string());
            Ok(Box::new(LibreTranslateProvider {
                base_url,
                api_key: ctx.libretranslate_api_key,
            }))
        }
        _ => Err(format!("unknown translator provider: {provider_id}")),
    }
}

pub fn build_file_asr(
    provider_id: &str,
    ctx: FileAsrBuildContext,
) -> Result<Box<dyn AsrFileEngine>, String> {
    match provider_id {
        "mock" => Ok(Box::new(MockFileAsrProvider)),
        "vibevoice" => {
            let repo_dir = ctx.vibevoice_dir.ok_or_else(|| {
                "--vibevoice-dir is required when --asr-provider vibevoice".to_string()
            })?;
            Ok(Box::new(VibeVoiceFileAsrProvider {
                python_bin: ctx.python_bin,
                repo_dir,
                model_path: ctx.model_path,
            }))
        }
        "openai" => {
            let api_key = ctx
                .openai_api_key
                .ok_or_else(|| "missing OPENAI_API_KEY for openai provider".to_string())?;
            let base_url = ctx
                .openai_base_url
                .unwrap_or_else(|| "https://api.openai.com".to_string());
            Ok(Box::new(OpenAiFileAsrProvider {
                api_key,
                base_url,
                model: ctx.openai_model,
            }))
        }
        "deepgram" => {
            let api_key = ctx
                .deepgram_api_key
                .ok_or_else(|| "missing DEEPGRAM_API_KEY for deepgram provider".to_string())?;
            let base_url = ctx
                .deepgram_base_url
                .unwrap_or_else(|| "https://api.deepgram.com".to_string());
            Ok(Box::new(DeepgramFileAsrProvider {
                api_key,
                base_url,
                model: ctx.deepgram_model,
            }))
        }
        "groq" => {
            let api_key = ctx
                .groq_api_key
                .ok_or_else(|| "missing GROQ_API_KEY for groq provider".to_string())?;
            let base_url = ctx
                .groq_base_url
                .unwrap_or_else(|| "https://api.groq.com/openai".to_string());
            Ok(Box::new(OpenAiFileAsrProvider {
                api_key,
                base_url,
                model: ctx.groq_model,
            }))
        }
        _ => Err(format!("unknown file ASR provider: {provider_id}")),
    }
}
