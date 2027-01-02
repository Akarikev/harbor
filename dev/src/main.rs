mod app;
mod gnome;

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode};
use std::thread::sleep;
use std::time::{Duration, SystemTime};

const CHECK: Duration = Duration::from_millis(300);

trait Running {
    fn has_ended(&mut self) -> io::Result<bool>;
}

struct Program(Child);

impl Program {
    fn start(command: &mut Command) -> io::Result<Self> {
        let name = command.get_program().display().to_string();
        let child = command.spawn();
        child
            .map(Self)
            .map_err(|error| io::Error::new(error.kind(), format!("{name}: {error}")))
    }

    fn has_ended(&mut self) -> io::Result<bool> {
        Ok(self.0.try_wait()?.is_some())
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn main() -> ExitCode {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("inside the workspace");
    let result = match std::env::args().nth(1).as_deref() {
        None => watch(root, &["app/src", "service/src"], app::App::start),
        Some("gnome") => watch(root, &["extension", "service/src"], gnome::Gnome::start),
        Some(_) => Err(io::Error::other("usage: cargo dev [gnome]")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn watch<R: Running>(
    root: &Path,
    sources: &[&str],
    start: impl Fn(&Path) -> io::Result<R>,
) -> io::Result<()> {
    let sources: Vec<PathBuf> = sources.iter().map(|source| root.join(source)).collect();
    let mut built = changed(&sources);
    if !build(root)? {
        return Err(io::Error::other("The build failed."));
    }
    let mut running = start(root)?;
    while !running.has_ended()? {
        sleep(CHECK);
        let now = changed(&sources);
        if now == built {
            continue;
        }
        built = now;
        if build(root)? {
            drop(running);
            running = start(root)?;
        }
    }
    Ok(())
}

fn build(root: &Path) -> io::Result<bool> {
    let packages = ["-p", "harbor", "-p", "harbor-service"];
    let mut cargo = Command::new(env!("CARGO"));
    let built = cargo
        .arg("build")
        .args(packages)
        .current_dir(root)
        .status()?;
    Ok(built.success())
}

fn changed(paths: &[PathBuf]) -> Option<SystemTime> {
    let mut newest = None;
    let mut pending = paths.to_vec();
    while let Some(path) = pending.pop() {
        if let Ok(entries) = path.read_dir() {
            pending.extend(entries.flatten().map(|entry| entry.path()));
        }
        let modified = path.metadata().and_then(|metadata| metadata.modified());
        newest = newest.max(modified.ok());
    }
    newest
}

fn program(root: &Path, name: &str) -> PathBuf {
    root.join("target/debug").join(name)
}
