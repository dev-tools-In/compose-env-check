mod compose;
mod dotenv;
mod expand;

use clap::Parser;
use expand::{Kind, Problem, Vars};
use serde::Serialize;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

#[derive(Parser)]
#[command(version, about)]
struct Args {
    /// Compose YAML to scan. Repeat to check multiple files before merging.
    #[arg(short = 'f', long = "file", value_name = "PATH")]
    files: Vec<PathBuf>,
    /// Read these env files in order instead of .env in the current directory.
    #[arg(long = "env-file", value_name = "PATH", conflicts_with = "no_env_file")]
    env_files: Vec<PathBuf>,
    /// Skip automatic .env loading.
    #[arg(long)]
    no_env_file: bool,
    /// Ignore the process environment for reproducible checks.
    #[arg(long)]
    no_shell: bool,
    /// Also flag empty values for plain references like $TAG or ${TAG}.
    #[arg(long)]
    strict: bool,
    /// Write a JSON array of findings to stdout.
    #[arg(long)]
    json: bool,
}

#[derive(Serialize)]
struct Finding {
    file: String,
    line: usize,
    variable: String,
    kind: Kind,
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|err| format!("{}: {err}", path.display()))
}

fn run(mut args: Args) -> Result<bool, String> {
    if args.files.is_empty() {
        let name = [
            "compose.yaml",
            "compose.yml",
            "docker-compose.yaml",
            "docker-compose.yml",
        ]
        .into_iter()
        .find(|p| Path::new(p).is_file())
        .ok_or("no Compose file in current directory, use -f PATH")?;
        args.files.push(name.into());
    }
    if args.env_files.is_empty()
        && !args.no_env_file
        && Path::new(".env")
            .try_exists()
            .map_err(|e| format!(".env: {e}"))?
    {
        args.env_files.push(".env".into());
    }
    let shell: Vars = if args.no_shell {
        Vars::new()
    } else {
        env::vars_os()
            .filter_map(|(k, v)| Some((k.into_string().ok()?, !v.is_empty())))
            .collect()
    };
    let mut vars = shell.clone();
    let mut findings = Vec::new();
    for (paths, is_env) in [(&args.env_files, true), (&args.files, false)] {
        for path in paths {
            let input = read(path)?;
            let report = |line, p: Problem| {
                findings.push(Finding {
                    file: path.display().to_string(),
                    line,
                    variable: p.variable,
                    kind: p.kind,
                })
            };
            if is_env {
                dotenv::load(&input, &mut vars, &shell, report)
            } else {
                compose::scan(&input, &vars, args.strict, report)
            }
            .map_err(|(line, why)| format!("{}:{line}: {why}", path.display()))?;
        }
    }
    if args.json {
        println!(
            "{}",
            serde_json::to_string(&findings).map_err(|e| e.to_string())?
        );
    } else if findings.is_empty() {
        println!("All checked Compose variable references resolved.");
    } else {
        for f in &findings {
            let why = match f.kind {
                Kind::Missing => "is unset and will expand to a blank string",
                Kind::Empty => "is empty (--strict)",
                Kind::RequiredMissing => "is required but unset",
                Kind::RequiredEmpty => "is required but empty",
            };
            println!("{}:{}: {} {why}", f.file, f.line, f.variable);
        }
        println!(
            "Set variables in the shell or an interpolation env file. A service's env_file only supplies the container."
        );
    }
    Ok(findings.is_empty())
}

fn main() -> ExitCode {
    match run(Args::parse()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}
