use std::process::Command;
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result};
use chrono::{Local, NaiveTime, TimeZone};

pub fn command(
    delay_seconds: u64,
    at: Option<String>,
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

    let initial_delay = initial_delay_seconds(delay_seconds, at.as_deref())?;
    let max_runs = count.or_else(|| every_seconds.is_none().then_some(1));
    if initial_delay > 0 {
        eprintln!("schedule: waiting {initial_delay}s before first run");
        thread::sleep(Duration::from_secs(initial_delay));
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

fn initial_delay_seconds(delay_seconds: u64, at: Option<&str>) -> Result<u64> {
    match (delay_seconds, at) {
        (seconds, None) => Ok(seconds),
        (0, Some(spec)) => seconds_until_local_time(spec),
        (_, Some(_)) => Err(anyhow::anyhow!(
            "use either --delay-seconds or --at, not both"
        )),
    }
}

fn seconds_until_local_time(spec: &str) -> Result<u64> {
    let time = parse_wall_clock_time(spec)?;
    let now = Local::now();
    let today = now.date_naive();
    let mut target = resolve_local_time(today.and_time(time))?;

    if target <= now {
        let tomorrow = today
            .succ_opt()
            .ok_or_else(|| anyhow::anyhow!("failed to compute next local day"))?;
        target = resolve_local_time(tomorrow.and_time(time))?;
    }

    Ok((target - now).num_seconds().max(0) as u64)
}

fn resolve_local_time(naive: chrono::NaiveDateTime) -> Result<chrono::DateTime<chrono::Local>> {
    Local
        .from_local_datetime(&naive)
        .single()
        .or_else(|| Local.from_local_datetime(&naive).earliest())
        .ok_or_else(|| anyhow::anyhow!("local time does not exist in the current timezone"))
}

fn parse_wall_clock_time(input: &str) -> Result<NaiveTime> {
    NaiveTime::parse_from_str(input, "%H:%M:%S")
        .or_else(|_| NaiveTime::parse_from_str(input, "%H:%M"))
        .with_context(|| "invalid --at time; expected HH:MM or HH:MM:SS")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wall_clock_time() {
        assert_eq!(
            parse_wall_clock_time("23:59").unwrap(),
            NaiveTime::from_hms_opt(23, 59, 0).unwrap()
        );
        assert_eq!(
            parse_wall_clock_time("07:08:09").unwrap(),
            NaiveTime::from_hms_opt(7, 8, 9).unwrap()
        );
    }

    #[test]
    fn rejects_invalid_wall_clock_time() {
        assert!(parse_wall_clock_time("24:00").is_err());
        assert!(parse_wall_clock_time("soon").is_err());
    }

    #[test]
    fn uses_delay_when_at_is_absent() {
        assert_eq!(initial_delay_seconds(5, None).unwrap(), 5);
    }

    #[test]
    fn rejects_delay_and_at_together() {
        assert!(initial_delay_seconds(5, Some("12:00")).is_err());
    }
}
