use serde::{Deserialize, Serialize};
use zbus::zvariant::Type;

pub const NAME: &str = "io.harbor.Service";
pub const PATH: &str = "/io/harbor/Service";

pub type Process = (u32, u64);
pub type Listing = (Vec<Port>, Vec<Usage>);
pub type Outcomes = Vec<(u32, u64, Outcome)>;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize, Type)]
pub struct Port {
    pub port: u16,
    pub addresses: Vec<String>,
    pub own: bool,
    pub owner: String,
    pub pid: u32,
    pub start_time: u64,
    pub name: String,
    pub command: String,
    pub path: String,
    pub started: u64,
    pub protected: bool,
}

impl Port {
    pub fn process(&self) -> Process {
        (self.pid, self.start_time)
    }

    pub fn stoppable(&self) -> bool {
        self.own && self.pid != 0 && !self.protected
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize, Type)]
pub struct Usage {
    pub cpu: f64,
    pub memory: u64,
}

impl Default for Usage {
    fn default() -> Self {
        Self {
            cpu: -1.0,
            memory: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, Type)]
#[serde(rename_all = "lowercase")]
#[zvariant(signature = "s")]
pub enum Outcome {
    Stopped,
    Running,
    Gone,
    Denied,
    Failed,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wire_format_is_the_documented_one() {
        let listing = <Listing>::SIGNATURE.to_string();
        assert_eq!(listing, "(a(qasbsutssstb)a(dt))");
        assert_eq!(<Outcomes>::SIGNATURE.to_string(), "a(uts)");
    }
}
