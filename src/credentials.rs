use std::{env, io};

#[cfg(unix)]
use std::{
    fs::File,
    io::Read,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::Stdio,
};

pub fn load() -> io::Result<String> {
    match env::var("OPENROUTER_API_KEY") {
        Ok(key) if !key.is_empty() => return validate(key),
        Err(env::VarError::NotUnicode(_)) => {
            return Err(io::Error::other("OPENROUTER_API_KEY must be valid UTF-8"));
        }
        _ => {}
    }

    #[cfg(unix)]
    {
        load_saved(&key_path()?)
    }
    #[cfg(not(unix))]
    {
        Err(io::Error::other(
            "set OPENROUTER_API_KEY to your OpenRouter key",
        ))
    }
}

fn validate(key: String) -> io::Result<String> {
    if key.is_empty() {
        return Err(io::Error::other("OpenRouter API key is empty"));
    }
    if !key
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(io::Error::other(
            "OpenRouter API key contains invalid characters",
        ));
    }
    Ok(key)
}

#[cfg(unix)]
fn key_path() -> io::Result<PathBuf> {
    crate::config::config_path("openrouter-key")
        .ok_or_else(|| io::Error::other("set HOME or XDG_CONFIG_HOME to an absolute path"))
}

#[cfg(unix)]
fn load_saved(path: &Path) -> io::Result<String> {
    let mut file = File::open(path).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            io::Error::other("run git-commit-msg auth or set OPENROUTER_API_KEY")
        } else {
            io::Error::other(format!("could not open {}: {error}", path.display()))
        }
    })?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.mode() & 0o077 != 0 {
        return Err(io::Error::other(format!(
            "{} must be a file accessible only to its owner",
            path.display()
        )));
    }
    let mut key = String::new();
    file.read_to_string(&mut key)?;
    validate(key.trim_end_matches('\n').to_owned())
}

#[cfg(unix)]
pub fn save_interactively() -> io::Result<()> {
    let path = key_path()?;
    // Bash restores the terminal's echo setting after its silent read.
    let input = crate::command("bash")
        .env_remove("BASH_ENV")
        .env_remove("SHELLOPTS")
        .stderr(Stdio::inherit())
        .args([
            "-c",
            r#"IFS= read -r -s -p 'OpenRouter API key: ' key </dev/tty
            result=$?
            printf '\n' >&2
            if [ "$result" -eq 0 ]; then printf '%s' "$key"; else exit "$result"; fi"#,
        ])
        .output()
        .map_err(|error| io::Error::other(format!("could not start Bash: {error}")))?;
    if !input.status.success() {
        return Err(io::Error::other(
            "could not read the API key from the terminal",
        ));
    }
    let key = validate(String::from_utf8(input.stdout).map_err(io::Error::other)?)?;
    crate::config::save(&path, &key)
        .map_err(|error| io::Error::other(format!("could not save {}: {error}", path.display())))?;
    println!("OpenRouter API key saved to {}", path.display());
    Ok(())
}

#[cfg(not(unix))]
pub fn save_interactively() -> io::Result<()> {
    Err(io::Error::other(
        "interactive key storage is available on Unix; set OPENROUTER_API_KEY instead",
    ))
}
