use std::time::Duration;

use zbus::connection::Builder;

const IDLE: Duration = Duration::from_secs(60);

fn main() -> zbus::Result<()> {
    zbus::block_on(harbor_service::serve(Builder::session(), IDLE))
}
