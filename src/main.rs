//! Resolve the command, call its library handler, and publish a single result.
use anyhow::Result;
use clap::Parser;
use git_constellation::{
    Options, card,
    cli::{CardFormat, Cli, Command, Source, owner_name},
    export::{render_bytes, svg_to_png},
    files, init, preview, stats, timelapse,
};
use std::{fmt::Display, path::PathBuf, process::ExitCode};

fn report<T: serde::Serialize + Display>(value: T, json: bool) -> Result<()> {
    if json {
        println!("{}", serde_json::to_string(&value)?);
    } else {
        println!("{value}");
    }
    Ok(())
}
fn acquire(source: Source) -> Result<git_constellation::Activity> {
    match (source.owner, source.from_file) {
        (Some(owner), None) => Ok(git_constellation::fetch::acquire(&owner)?),
        (None, Some(path)) => Ok(files::load(&path)?),
        _ => anyhow::bail!("select one activity source"),
    }
}
fn run() -> Result<()> {
    let Cli { global, command } = Cli::parse();
    let overrides = global.into_overrides();
    let options = || Options::resolve(&overrides);
    let path = match command {
        Command::Fetch { owner, out } => files::write(
            &out,
            &serde_json::to_vec_pretty(&git_constellation::fetch::acquire(&owner)?)?,
        )?,
        Command::Render(a) => {
            let options = options()?;
            let bytes = render_bytes(
                &acquire(a.source)?,
                &options,
                a.format,
                a.scale,
                a.paper_grain,
            )?;
            files::write(
                &a.out
                    .unwrap_or_else(|| format!("constellation.{}", a.format.extension()).into()),
                &bytes,
            )?
        }
        Command::Stats(a) => {
            return report(stats::summary(&acquire(a.source)?, &options()?)?, a.json);
        }
        Command::Explain {
            repo,
            from_file,
            json,
        } => {
            let activity = match from_file {
                Some(path) => files::load(&path)?,
                None => {
                    let owner = repo.split_once('/').and_then(|(s, r)| {
                        owner_name(s).ok().filter(|_| {
                            r.bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
                        })
                    });
                    let owner = owner.unwrap_or_else(|| {
                        clap::Error::raw(
                            clap::error::ErrorKind::ValueValidation,
                            "live explain requires OWNER/REPO",
                        )
                        .exit()
                    });
                    git_constellation::fetch::acquire(&owner)?
                }
            };
            return report(stats::explain(&activity, &options()?, &repo)?, json);
        }
        Command::Card {
            source,
            out,
            format,
            scale,
        } => {
            let sky = card::render(&acquire(source)?, &options()?)?;
            let (ext, bytes) = match format {
                CardFormat::Svg => ("svg", sky.into_bytes()),
                CardFormat::Png => ("png", svg_to_png(&sky, scale)?),
            };
            files::write(
                &out.unwrap_or_else(|| PathBuf::from(format!("constellation-card.{ext}"))),
                &bytes,
            )?
        }
        Command::Timelapse {
            source,
            out,
            frames,
            scale,
        } => files::write(
            &out,
            &timelapse::render(&acquire(source)?, &options()?, frames, scale)?,
        )?,
        Command::Preview { from_file, port } => {
            return Ok(preview::run(&from_file, overrides, port)?);
        }
        Command::Init { dir, profile } => {
            for msg in init::create_mode(&dir, profile)? {
                println!("{msg}");
            }
            if profile {
                println!("Follow PROFILE.md in the initialized directory.");
                return Ok(());
            }
            println!(
                "From {}: constel render --from-file examples/activity.json --out constellation.svg",
                stats::terminal(&dir.display().to_string())
            );
            println!(
                "For a standalone workflow, place the complete M8 crate in tools/git-constellation/."
            );
            return Ok(());
        }
    };
    println!("wrote {}", stats::terminal(&path.display().to_string()));
    Ok(())
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {}", stats::terminal(&e.to_string()));
            ExitCode::FAILURE
        }
    }
}
