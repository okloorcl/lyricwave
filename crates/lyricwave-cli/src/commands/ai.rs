use std::path::PathBuf;

use anyhow::{Context, Result};
use lyricwave_core::ai::{OpenAiTextRequest, openai_text};

use crate::cli::AiTextTaskArg;

pub fn text(
    text: Option<String>,
    input_file: Option<PathBuf>,
    out: Option<PathBuf>,
    task: AiTextTaskArg,
    target_lang: String,
    prompt: Option<String>,
    model: String,
    max_output_tokens: Option<u32>,
) -> Result<()> {
    let input = read_input(text, input_file)?;
    let instructions = instructions_for(task, &target_lang, prompt)?;
    let api_key =
        std::env::var("OPENAI_API_KEY").context("missing OPENAI_API_KEY for ai text command")?;
    let base_url =
        std::env::var("OPENAI_BASE_URL").unwrap_or_else(|_| "https://api.openai.com".to_string());
    let output = openai_text(&OpenAiTextRequest {
        api_key,
        base_url,
        model,
        instructions,
        input,
        max_output_tokens,
    })
    .map_err(anyhow::Error::msg)?;

    if let Some(path) = out {
        std::fs::write(&path, &output)
            .with_context(|| format!("failed to write AI output to {}", path.display()))?;
        println!("ai_output_file: {}", path.display());
    } else {
        println!("{output}");
    }

    Ok(())
}

fn read_input(text: Option<String>, input_file: Option<PathBuf>) -> Result<String> {
    match (text, input_file) {
        (Some(_), Some(_)) => Err(anyhow::anyhow!(
            "use either --text or --input-file, not both"
        )),
        (Some(text), None) => Ok(text),
        (None, Some(path)) => std::fs::read_to_string(&path)
            .with_context(|| format!("failed to read {}", path.display())),
        (None, None) => Err(anyhow::anyhow!("either --text or --input-file is required")),
    }
}

fn instructions_for(
    task: AiTextTaskArg,
    target_lang: &str,
    prompt: Option<String>,
) -> Result<String> {
    let instructions = match task {
        AiTextTaskArg::Summarize => {
            "Summarize the transcript clearly. Preserve names, decisions, dates, and action items when present."
                .to_string()
        }
        AiTextTaskArg::PolishLyrics => {
            "Polish the lyrics while preserving line breaks, timing intent, imagery, and the original language. Do not add commentary."
                .to_string()
        }
        AiTextTaskArg::TranslatePolish => format!(
            "Translate the lyrics into {target_lang}, then polish them so they read naturally as singable lyrics. Preserve line breaks and do not add commentary."
        ),
        AiTextTaskArg::Analyze => {
            "Analyze the text. Return concise sections for theme, mood, notable phrases, speaker/voice, and follow-up opportunities."
                .to_string()
        }
        AiTextTaskArg::Custom => prompt
            .filter(|prompt| !prompt.trim().is_empty())
            .ok_or_else(|| anyhow::anyhow!("--prompt is required with --task custom"))?,
    };
    Ok(instructions)
}
