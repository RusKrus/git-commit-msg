mod changes;
mod config;
mod credentials;
mod openrouter;

use std::{
    env, io,
    process::{Command, ExitCode, Stdio},
};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("git-commit-msg: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> io::Result<()> {
    let args = env::args_os()
        .skip(1)
        .map(|arg| {
            arg.into_string()
                .map_err(|_| io::Error::other("arguments must be valid UTF-8"))
        })
        .collect::<io::Result<Vec<_>>>()?;
    let preview = match args.as_slice() {
        [command] if matches!(command.as_str(), "-h" | "--help") => {
            println!(
                "Usage: git-commit-msg [--model <id>] [--max-tokens <n>]\n       git-commit-msg --preview\n       git-commit-msg auth\n       git-commit-msg model [<id>]\n       git-commit-msg max-tokens [<n>]\n\n\
                 Generate a commit message for staged, unstaged and untracked changes.\n\n\
                 --preview     Print the Git context without contacting OpenRouter.\n\
                 --model       Use a model for this run only.\n\
                 --max-tokens  Set the output token limit for this run only.\n\
                 model         Print the active model or save the given model ID.\n\
                 max-tokens    Print the active output limit or save the given limit.\n\
                 auth          Prompt for an OpenRouter key and save it locally.\n\n\
                 OPENROUTER_API_KEY overrides the saved key.\n\
                 Model priority: --model, OPENROUTER_MODEL, saved model, openai/gpt-6-luna.\n\
                 Limit priority: --max-tokens, OPENROUTER_MAX_TOKENS, saved limit, 512."
            );
            return Ok(());
        }
        [command] if command == "auth" => return credentials::save_interactively(),
        [command] if command == "model" => {
            println!("{}", config::model(None)?);
            return Ok(());
        }
        [command, id] if command == "model" => return config::save_model(id),
        [command] if command == "max-tokens" => {
            println!("{}", config::max_tokens()?);
            return Ok(());
        }
        [command, limit] if command == "max-tokens" => return config::save_max_tokens(limit),
        [command] if command == "--preview" => true,
        _ => false,
    };

    let mut model_override = None;
    let mut tokens_override = None;
    if !preview {
        for pair in args.chunks(2) {
            match pair {
                [flag, id] if flag == "--model" => {
                    config::validate_model(id)?;
                    model_override = Some(id.as_str());
                }
                [flag, limit] if flag == "--max-tokens" => {
                    tokens_override = Some(config::parse_max_tokens(limit)?);
                }
                _ => return Err(io::Error::other("see git-commit-msg --help")),
            }
        }
    }

    let Some(context) = changes::collect()? else {
        eprintln!("No Git changes to describe.");
        return Ok(());
    };

    if preview {
        print!("{context}");
    } else {
        let model = config::model(model_override)?;
        let max_tokens = match tokens_override {
            Some(limit) => limit,
            None => config::max_tokens()?,
        };
        println!("{}", openrouter::generate(&context, &model, max_tokens)?);
    }
    Ok(())
}

fn command(program: &str) -> Command {
    let mut command = Command::new(program);
    command.env_remove("OPENROUTER_API_KEY");
    command.stdin(Stdio::null());
    command
}
