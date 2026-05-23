use std::process::Command;
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result};

pub fn command(
    delay_seconds: u64,
    every_seconds: Option<u64>,
    count: Option<u32>,
    nested_args: Vec<String>,
) -> Result<()> {
    if nested_args.is_empty() {
        return Err(anyhow::anyhow!("scheduled command arguments are required"));
    }
    if matches!(every_seconds, Some(0)) {
        return Err(anyhow::anyhow!("--every-seconds must be greater than 0"));
    }

    let max_runs = count.or_else(|| every_seconds.is_none().then_some(1));
    if delay_seconds > 0 {
        eprintln!("schedule: waiting {delay_seconds}s before first run");
        thread::sleep(Duration::from_secs(delay_seconds));
    }

    let exe = std::env::current_exe().context("failed to resolve current lyricwave executable")?;
    let mut run_index = 0u32;
    loop {
        if max_runs.is_some_and(|limit| run_index >= limit) {
            break;
        }
        run_index += 1;
        eprintln!(
            "schedule: run {run_index} -> lyricwave {}",
            nested_args.join(" ")
        );

        let status = Command::new(&exe)
            .args(&nested_args)
            .status()
            .with_context(|| format!("failed to start scheduled command {}", exe.display()))?;
        if !status.success() {
            return Err(anyhow::anyhow!(
                "scheduled command failed on run {run_index} with status {status}"
            ));
        }

        if max_runs.is_some_and(|limit| run_index >= limit) {
            break;
        }
        match every_seconds {
            Some(seconds) => {
                eprintln!("schedule: waiting {seconds}s before next run");
                thread::sleep(Duration::from_secs(seconds));
            }
            None => break,
        }
    }

    Ok(())
}
