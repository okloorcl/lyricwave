use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct PluginManifest {
    id: String,
    name: Option<String>,
    version: Option<String>,
    #[serde(default)]
    commands: Vec<PluginCommand>,
}

#[derive(Debug, Deserialize)]
struct PluginCommand {
    id: String,
    description: Option<String>,
    program: String,
    #[serde(default)]
    args: Vec<String>,
    timeout_seconds: Option<u64>,
}

struct DiscoveredPlugin {
    manifest_path: PathBuf,
    manifest: PluginManifest,
}

pub fn list(extra_dirs: Vec<PathBuf>) -> Result<()> {
    let plugins = discover_plugins(&extra_dirs)?;
    if plugins.is_empty() {
        println!("plugins: none");
        return Ok(());
    }

    println!("plugins:");
    for plugin in plugins {
        let manifest = plugin.manifest;
        println!(
            "- id={} name={} version={} manifest={}",
            manifest.id,
            manifest.name.unwrap_or_else(|| "-".to_string()),
            manifest.version.unwrap_or_else(|| "-".to_string()),
            plugin.manifest_path.display()
        );
        for command in manifest.commands {
            println!(
                "  command={} program={} timeout={} note={}",
                command.id,
                command.program,
                command
                    .timeout_seconds
                    .map(|seconds| seconds.to_string())
                    .unwrap_or_else(|| "-".to_string()),
                command.description.unwrap_or_else(|| "-".to_string())
            );
        }
    }
    Ok(())
}

pub fn run(
    extra_dirs: Vec<PathBuf>,
    plugin_id: String,
    command_id: String,
    timeout_seconds: Option<u64>,
    extra_args: Vec<String>,
) -> Result<()> {
    let plugins = discover_plugins(&extra_dirs)?;
    let plugin = plugins
        .into_iter()
        .find(|plugin| plugin.manifest.id == plugin_id)
        .ok_or_else(|| anyhow::anyhow!("plugin not found: {plugin_id}"))?;
    let command = plugin
        .manifest
        .commands
        .into_iter()
        .find(|command| command.id == command_id)
        .ok_or_else(|| {
            anyhow::anyhow!(
                "command not found: {} in plugin {}",
                command_id,
                plugin.manifest.id
            )
        })?;

    let working_dir = plugin
        .manifest_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let mut child = Command::new(&command.program);
    child.current_dir(&working_dir);
    child.args(&command.args);
    child.args(extra_args);
    child.env("LYRICWAVE_PLUGIN_ID", &plugin.manifest.id);
    child.env("LYRICWAVE_PLUGIN_DIR", &working_dir);

    let timeout = timeout_seconds.or(command.timeout_seconds);
    let mut child = child.spawn().with_context(|| {
        format!(
            "failed to start plugin command {} from {}",
            command.id,
            plugin.manifest_path.display()
        )
    })?;
    let status = wait_with_optional_timeout(&mut child, timeout, &command.id)?;
    if !status.success() {
        return Err(anyhow::anyhow!(
            "plugin command {} failed with status {status}",
            command.id
        ));
    }

    Ok(())
}

fn wait_with_optional_timeout(
    child: &mut Child,
    timeout_seconds: Option<u64>,
    command_id: &str,
) -> Result<ExitStatus> {
    let Some(timeout_seconds) = timeout_seconds else {
        return child
            .wait()
            .with_context(|| format!("failed waiting for plugin command {command_id}"));
    };
    if timeout_seconds == 0 {
        return Err(anyhow::anyhow!("plugin timeout must be greater than 0"));
    }

    let deadline = Instant::now() + Duration::from_secs(timeout_seconds);
    loop {
        if let Some(status) = child
            .try_wait()
            .with_context(|| format!("failed polling plugin command {command_id}"))?
        {
            return Ok(status);
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(anyhow::anyhow!(
                "plugin command {command_id} timed out after {timeout_seconds}s"
            ));
        }
        thread::sleep(Duration::from_millis(50));
    }
}

fn discover_plugins(extra_dirs: &[PathBuf]) -> Result<Vec<DiscoveredPlugin>> {
    let mut roots = default_plugin_roots();
    roots.extend(extra_dirs.iter().cloned());

    let mut seen = HashSet::new();
    let mut plugins = Vec::new();
    for root in roots {
        for manifest_path in manifest_paths(&root)? {
            if !seen.insert(manifest_path.clone()) {
                continue;
            }
            let text = std::fs::read_to_string(&manifest_path)
                .with_context(|| format!("failed to read {}", manifest_path.display()))?;
            let manifest: PluginManifest = toml::from_str(&text)
                .with_context(|| format!("failed to parse {}", manifest_path.display()))?;
            plugins.push(DiscoveredPlugin {
                manifest_path,
                manifest,
            });
        }
    }
    plugins.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
    Ok(plugins)
}

fn default_plugin_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(value) = std::env::var_os("LYRICWAVE_PLUGIN_PATH") {
        roots.extend(std::env::split_paths(&value));
    }
    if let Some(config_dir) = dirs::config_dir() {
        roots.push(config_dir.join("lyricwave").join("plugins"));
    }
    roots.push(PathBuf::from("plugins"));
    roots
}

fn manifest_paths(root: &Path) -> Result<Vec<PathBuf>> {
    if !root.exists() {
        return Ok(Vec::new());
    }
    if root.is_file() {
        return Ok(vec![root.to_path_buf()]);
    }

    let root_manifest = root.join("lyricwave-plugin.toml");
    let mut paths = Vec::new();
    if root_manifest.is_file() {
        paths.push(root_manifest);
    }

    for entry in
        std::fs::read_dir(root).with_context(|| format!("failed to read {}", root.display()))?
    {
        let entry = entry?;
        let path = entry.path().join("lyricwave-plugin.toml");
        if path.is_file() {
            paths.push(path);
        }
    }
    Ok(paths)
}
