use std::{
    env,
    fs::{self, DirBuilder, OpenOptions},
    io::{self, Write},
    num::NonZeroU32,
    path::{Path, PathBuf},
    process,
};

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};

const DEFAULT_MODEL: &str = "openai/gpt-6-luna";
const DEFAULT_MAX_TOKENS: NonZeroU32 = NonZeroU32::new(512).unwrap();

pub fn model(override_id: Option<&str>) -> io::Result<String> {
    let id = match override_id {
        Some(id) => id.into(),
        None => read_setting("OPENROUTER_MODEL", "openrouter-model")?
            .unwrap_or_else(|| DEFAULT_MODEL.into()),
    };
    validate_model(&id)?;
    Ok(id)
}

pub fn max_tokens() -> io::Result<NonZeroU32> {
    match read_setting("OPENROUTER_MAX_TOKENS", "openrouter-max-tokens")? {
        Some(limit) => parse_max_tokens(&limit),
        None => Ok(DEFAULT_MAX_TOKENS),
    }
}

pub fn parse_max_tokens(limit: &str) -> io::Result<NonZeroU32> {
    limit
        .parse()
        .map_err(|_| io::Error::other("max-tokens must be a positive integer"))
}

pub fn save_max_tokens(limit: &str) -> io::Result<()> {
    let limit = parse_max_tokens(limit)?;
    save_setting("openrouter-max-tokens", &limit.to_string())?;
    println!("Saved OpenRouter output limit: {limit} tokens");
    Ok(())
}

fn read_setting(env_name: &str, file: &str) -> io::Result<Option<String>> {
    match env::var(env_name) {
        Ok(value) if !value.is_empty() => return Ok(Some(value)),
        Err(env::VarError::NotUnicode(_)) => {
            return Err(io::Error::other(format!("{env_name} must be valid UTF-8")));
        }
        _ => {}
    }
    let Some(path) = config_path(file) else {
        return Ok(None);
    };
    match fs::read_to_string(&path) {
        Ok(value) => Ok(Some(value.trim_end_matches('\n').into())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(io::Error::other(format!(
            "could not read {}: {error}",
            path.display()
        ))),
    }
}

pub fn save_model(id: &str) -> io::Result<()> {
    validate_model(id)?;
    save_setting("openrouter-model", id)?;
    println!("Saved OpenRouter model: {id}");
    Ok(())
}

fn save_setting(file: &str, value: &str) -> io::Result<()> {
    let path = config_path(file)
        .ok_or_else(|| io::Error::other("could not locate the user configuration directory"))?;
    save(&path, value)
}

pub fn validate_model(id: &str) -> io::Result<()> {
    if id.is_empty()
        || id.starts_with('-')
        || id.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(io::Error::other(
            "enter an OpenRouter model ID, such as openai/gpt-6-luna",
        ));
    }
    Ok(())
}

pub fn config_path(file: &str) -> Option<PathBuf> {
    let config = absolute_env_path("XDG_CONFIG_HOME").or_else(|| {
        if cfg!(windows) {
            absolute_env_path("APPDATA")
        } else {
            absolute_env_path("HOME").map(|home| home.join(".config"))
        }
    })?;
    Some(config.join("git-commit-msg").join(file))
}

fn absolute_env_path(key: &str) -> Option<PathBuf> {
    env::var_os(key)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

pub fn save(path: &Path, value: &str) -> io::Result<()> {
    let directory = path.parent().expect("file has a configuration directory");
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    builder.mode(0o700);
    builder.create(directory)?;

    let mut temp_name = path
        .file_name()
        .expect("configuration filename")
        .to_os_string();
    temp_name.push(format!(".{}.tmp", process::id()));
    let temp = directory.join(temp_name);
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options.open(&temp)?;
    let result = (|| {
        writeln!(file, "{value}")?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}
