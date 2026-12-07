use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const WSL_LOCALHOST: &str = r"\\wsl.localhost\";
const WSL_CACHE_TTL: Duration = Duration::from_secs(5);
const WSL_READY_TTL: Duration = Duration::from_secs(30);

fn wsl_tail(path: &Path) -> Option<&str> {
    let s = path.to_str()?;
    let lower = s.to_ascii_lowercase();
    for prefix in [
        r"\\wsl$\",
        WSL_LOCALHOST,
        r"\\?\unc\wsl$\",
        r"\\?\unc\wsl.localhost\",
    ] {
        if lower.starts_with(prefix) {
            return Some(&s[prefix.len()..]);
        }
    }
    None
}

pub fn normalize_wsl_unc_path(path: PathBuf) -> PathBuf {
    wsl_tail(&path).map_or_else(
        || path.clone(),
        |tail| PathBuf::from(format!("{WSL_LOCALHOST}{tail}")),
    )
}

pub fn wsl_distro_name(path: &Path) -> Option<String> {
    wsl_tail(path)?
        .split(['\\', '/'])
        .next()
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

fn is_user_wsl_distro(name: &str) -> bool {
    !name.to_ascii_lowercase().starts_with("docker-desktop")
}

use std::sync::{Arc, Mutex, OnceLock};

/// Last listing, when it was taken, and whether a refresh is running.
type RootCache = Arc<Mutex<Option<(Instant, Vec<PathBuf>, bool)>>>;
static WSL_ROOT_CACHE: OnceLock<RootCache> = OnceLock::new();

pub fn list_wsl_roots() -> Vec<PathBuf> {
    let cache_arc = WSL_ROOT_CACHE
        .get_or_init(|| Arc::new(Mutex::new(None)))
        .clone();
    let mut cache = cache_arc
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    if let Some((last_update, roots, is_updating)) = &mut *cache {
        if last_update.elapsed() < WSL_CACHE_TTL {
            return roots.clone();
        }
        if !*is_updating {
            *is_updating = true;
            let cache_clone = cache_arc.clone();
            std::thread::spawn(move || {
                let new_roots = collect_wsl_roots();
                if let Ok(mut c) = cache_clone.lock() {
                    *c = Some((Instant::now(), new_roots, false));
                }
            });
        }
        return roots.clone();
    }

    let roots = collect_wsl_roots();
    *cache = Some((Instant::now(), roots.clone(), false));
    roots
}

/// `wsl.exe --list` first (~0.1 s, includes stopped distros). Reading
/// `\\wsl.localhost` is only the fallback: while a distro is stopped it blocked
/// ~11 s before failing with `ERROR_NETNAME_DELETED`.
fn collect_wsl_roots() -> Vec<PathBuf> {
    let roots = list_wsl_roots_command();
    if roots.is_empty() {
        list_wsl_roots_unc()
    } else {
        roots
    }
}

fn list_wsl_roots_unc() -> Vec<PathBuf> {
    std::fs::read_dir(WSL_LOCALHOST)
        .ok()
        .into_iter()
        .flat_map(|entries| entries.filter_map(Result::ok))
        .filter_map(|entry| {
            entry
                .file_type()
                .ok()
                .filter(std::fs::FileType::is_dir)
                .map(|_| normalize_wsl_unc_path(entry.path()))
                .filter(|path| wsl_distro_name(path).is_some_and(|name| is_user_wsl_distro(&name)))
        })
        .collect()
}

fn list_wsl_roots_command() -> Vec<PathBuf> {
    use std::os::windows::process::CommandExt;

    let Ok(output) = std::process::Command::new("wsl.exe")
        .args(["--list", "--quiet"])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
    else {
        return Vec::new();
    };
    parse_wsl_list_output(&output.stdout)
        .into_iter()
        .filter(|name| is_user_wsl_distro(name))
        .map(|name| PathBuf::from(format!("{WSL_LOCALHOST}{name}")))
        .collect()
}

pub fn ensure_wsl_ready(path: &Path) -> anyhow::Result<()> {
    use anyhow::Context;
    use std::collections::HashMap;
    use std::os::windows::process::CommandExt;
    use std::sync::{Mutex, OnceLock};
    static READY_CACHE: OnceLock<Mutex<HashMap<String, Instant>>> = OnceLock::new();

    let Some(distro) = wsl_distro_name(path) else {
        return Ok(());
    };
    let cache = READY_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if cache
        .lock()
        .ok()
        .and_then(|ready| ready.get(&distro.to_ascii_lowercase()).copied())
        .is_some_and(|last_ready| last_ready.elapsed() < WSL_READY_TTL)
    {
        return Ok(());
    }
    let status = std::process::Command::new("wsl.exe")
        .args(["-d", &distro, "--", "true"])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .status()
        .with_context(|| format!("failed to start WSL distro {distro}"))?;
    if !status.success() {
        anyhow::bail!("WSL distro {distro} is not available");
    }
    if let Ok(mut ready) = cache.lock() {
        ready.insert(distro.to_ascii_lowercase(), Instant::now());
    }
    Ok(())
}

fn parse_wsl_list_output(bytes: &[u8]) -> Vec<String> {
    let text = if bytes.len() >= 2 && bytes[1] == 0 {
        let words = bytes
            .chunks_exact(2)
            .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
            .collect::<Vec<_>>();
        String::from_utf16_lossy(&words)
    } else {
        String::from_utf8_lossy(bytes).replace('\0', "")
    };
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_wsl_dollar_to_localhost() {
        assert_eq!(
            normalize_wsl_unc_path(PathBuf::from(r"\\wsl$\Ubuntu\home\a")),
            PathBuf::from(r"\\wsl.localhost\Ubuntu\home\a")
        );
    }

    #[test]
    fn keeps_wsl_localhost_stable() {
        let path = PathBuf::from(r"\\wsl.localhost\Ubuntu\home\a");
        assert_eq!(normalize_wsl_unc_path(path.clone()), path);
    }

    #[test]
    fn parses_utf16_wsl_list_output() {
        let bytes = "Arch\r\ndocker-desktop\r\n"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>();
        assert_eq!(
            parse_wsl_list_output(&bytes),
            vec!["Arch".to_string(), "docker-desktop".to_string()]
        );
    }

    #[test]
    fn extracts_wsl_distro_name() {
        assert_eq!(
            wsl_distro_name(Path::new(r"\\wsl.localhost\Arch")),
            Some("Arch".to_string())
        );
    }

    #[test]
    fn filters_docker_internal_distros() {
        assert!(is_user_wsl_distro("Arch"));
        assert!(!is_user_wsl_distro("docker-desktop"));
        assert!(!is_user_wsl_distro("docker-desktop-data"));
    }
}
