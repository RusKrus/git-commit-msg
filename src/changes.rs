use std::{
    ffi::OsStr,
    fmt::Write as _,
    io::{self, Read},
    path::Path,
    process::{Command, Stdio},
};

const STATUS_LIMIT: usize = 32 * 1024;
const TRACKED_LIMIT: usize = 24 * 1024;
const UNTRACKED_LIMIT: usize = 32 * 1024;
const UNTRACKED_FILE_LIMIT: usize = 4 * 1024;
const DIFF_FLAGS: &[&str] = &[
    "--no-color",
    "--no-ext-diff",
    "--no-textconv",
    "--ignore-submodules=none",
];

pub fn collect() -> io::Result<Option<String>> {
    let (root, truncated) = git_output(
        crate::command("git").args(["rev-parse", "--show-toplevel"]),
        STATUS_LIMIT,
        false,
    )?;
    if truncated {
        return Err(io::Error::other("Git repository path exceeds 32 KiB"));
    }
    let root = root.strip_suffix(b"\n").unwrap_or(&root);
    let root = Path::new(path_from_git(root)?);
    let git = || {
        let mut command = crate::command("git");
        command.current_dir(root).env("GIT_OPTIONAL_LOCKS", "0");
        command
    };

    let (status, truncated) = git_output(
        git().args([
            "status",
            "--porcelain=v1",
            "--untracked-files=all",
            "--ignore-submodules=none",
        ]),
        STATUS_LIMIT,
        false,
    )?;
    if truncated {
        return Err(io::Error::other(
            "Git status exceeds the 32 KiB context limit",
        ));
    }
    if status.is_empty() {
        return Ok(None);
    }

    let mut context = String::from("Git status (index / working tree):\n");
    context.push_str(&String::from_utf8_lossy(&status));

    for (heading, args) in [
        ("Staged changes", &["diff", "--cached"][..]),
        ("Unstaged changes", &["diff"][..]),
    ] {
        let (diff, truncated) = git_output(
            git().args(args).args(DIFF_FLAGS).arg("--"),
            TRACKED_LIMIT,
            false,
        )?;
        append_diff(&mut context, heading, &diff, truncated);
    }

    let (paths, truncated) = git_output(
        git().args(["ls-files", "--others", "--exclude-standard", "-z"]),
        STATUS_LIMIT,
        false,
    )?;
    if truncated {
        return Err(io::Error::other("Untracked path list exceeds 32 KiB"));
    }

    let mut remaining = UNTRACKED_LIMIT;
    for path in paths
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
    {
        if remaining == 0 {
            context.push_str("\n[Remaining untracked patches omitted. See Git status above.]\n");
            break;
        }
        let (diff, truncated) = git_output(
            git()
                .args(["diff", "--no-index"])
                .args(DIFF_FLAGS)
                .args(["--", "/dev/null"])
                .arg(Path::new(".").join(path_from_git(path)?)),
            remaining.min(UNTRACKED_FILE_LIMIT),
            true,
        )?;
        remaining -= diff.len();
        append_diff(&mut context, "Untracked file", &diff, truncated);
    }
    Ok(Some(context))
}

fn append_diff(context: &mut String, heading: &str, diff: &[u8], truncated: bool) {
    if !diff.is_empty() {
        let _ = writeln!(context, "\n{heading}:\n{}", String::from_utf8_lossy(diff));
    }
    if truncated {
        context.push_str("[Patch truncated. See Git status above.]\n");
    }
}

fn git_output(
    command: &mut Command,
    limit: usize,
    allow_difference: bool,
) -> io::Result<(Vec<u8>, bool)> {
    let mut child = command.stdout(Stdio::piped()).spawn()?;
    let mut bytes = Vec::new();
    let read = child
        .stdout
        .take()
        .expect("Git stdout is piped")
        .take((limit + 1) as u64)
        .read_to_end(&mut bytes);
    let truncated = bytes.len() > limit;
    if truncated || read.is_err() {
        let _ = child.kill();
    }
    let status = child.wait()?;
    read?;
    if !truncated && !(status.success() || allow_difference && status.code() == Some(1)) {
        return Err(io::Error::other(format!("Git command failed ({status})")));
    }
    bytes.truncate(limit);
    Ok((bytes, truncated))
}

#[cfg(unix)]
fn path_from_git(bytes: &[u8]) -> io::Result<&OsStr> {
    use std::os::unix::ffi::OsStrExt;
    Ok(OsStr::from_bytes(bytes))
}

#[cfg(not(unix))]
fn path_from_git(bytes: &[u8]) -> io::Result<&OsStr> {
    std::str::from_utf8(bytes)
        .map(OsStr::new)
        .map_err(io::Error::other)
}
