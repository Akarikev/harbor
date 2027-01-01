use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::{fs, io};

use crate::{Program, Running, program};

const EXTENSION: &str = "harbor@io.harbor.app";
const SERVICE: &str = "io.harbor.Service.service";
const SETTINGS: &str = "[org/gnome/shell]
enabled-extensions=['harbor@io.harbor.app']
welcome-dialog-last-shown-version='999'
";

pub struct Gnome {
    shell: Program,
    _bus: Program,
}

impl Gnome {
    pub fn start(root: &Path) -> io::Result<Self> {
        let home = root.join("target/gnome");
        if home.exists() {
            fs::remove_dir_all(&home)?;
        }
        let data = home.join("data");
        let extension = data.join("gnome-shell/extensions").join(EXTENSION);
        copy(&root.join("extension"), &extension)?;
        compile_schemas(&extension.join("schemas"))?;
        write(&home.join("config/glib-2.0/settings/keyfile"), SETTINGS)?;
        let service = fs::read_to_string(root.join("service").join(SERVICE))?;
        let path = program(root, "harbor-service");
        let service = service.replace("/usr/libexec/harbor-service", &path.to_string_lossy());
        write(&data.join("dbus-1/services").join(SERVICE), &service)?;

        let (bus, address) = start_bus(&data)?;
        let shell = Program::start(
            Command::new("gnome-shell")
                .arg("--devkit")
                .env("DBUS_SESSION_BUS_ADDRESS", address)
                .env("GSETTINGS_BACKEND", "keyfile")
                .env("XDG_CACHE_HOME", home.join("cache"))
                .env("XDG_CONFIG_HOME", home.join("config"))
                .env("XDG_DATA_HOME", &data)
                .env("XDG_STATE_HOME", home.join("state")),
        )?;
        Ok(Self { shell, _bus: bus })
    }
}

impl Running for Gnome {
    fn has_ended(&mut self) -> io::Result<bool> {
        self.shell.has_ended()
    }
}

fn start_bus(data: &Path) -> io::Result<(Program, String)> {
    let mut bus = Program::start(
        Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address"])
            .env("XDG_DATA_HOME", data)
            .stdout(Stdio::piped()),
    )?;
    let mut address = String::new();
    let output = bus.0.stdout.as_mut().expect("piped");
    BufReader::new(output).read_line(&mut address)?;
    Ok((bus, address.trim().to_owned()))
}

fn copy(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in from.read_dir()? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn compile_schemas(directory: &Path) -> io::Result<()> {
    let compiled = Command::new("glib-compile-schemas")
        .arg(directory)
        .status()?;
    if compiled.success() {
        Ok(())
    } else {
        Err(io::Error::other("The settings schema is not valid."))
    }
}

fn write(path: &Path, text: &str) -> io::Result<()> {
    fs::create_dir_all(path.parent().expect("a file in a directory"))?;
    fs::write(path, text)
}
