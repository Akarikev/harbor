use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{Program, Running, program};

pub struct App {
    app: Program,
    service: Program,
    service_path: PathBuf,
}

impl App {
    pub fn start(root: &Path) -> io::Result<Self> {
        let bundle = root.join("target/app");
        let icon = bundle.join("usr/share/icons/hicolor/symbolic/apps/harbor-symbolic.svg");
        fs::create_dir_all(icon.parent().expect("inside the bundle"))?;
        fs::copy(root.join("extension/icons/harbor-symbolic.svg"), icon)?;
        let service_path = program(root, "harbor-service");
        let service = Program::start(&mut Command::new(&service_path))?;
        let mut app = Command::new(program(root, "harbor"));
        let app = Program::start(app.env("APPDIR", bundle).env_remove("XDG_CURRENT_DESKTOP"))?;
        Ok(Self {
            app,
            service,
            service_path,
        })
    }
}

impl Running for App {
    fn has_ended(&mut self) -> io::Result<bool> {
        if self.service.has_ended()? {
            self.service = Program::start(&mut Command::new(&self.service_path))?;
        }
        self.app.has_ended()
    }
}
