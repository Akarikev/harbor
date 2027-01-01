use std::path::PathBuf;

pub fn service() -> Option<PathBuf> {
    root().map(|root| root.join("usr/libexec/harbor-service"))
}

pub fn icons() -> Option<PathBuf> {
    root().map(|root| root.join("usr/share/icons"))
}

fn root() -> Option<PathBuf> {
    std::env::var_os("APPDIR").map(PathBuf::from)
}
