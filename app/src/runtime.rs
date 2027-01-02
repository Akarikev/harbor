use std::future::Future;
use std::io;

use tokio::runtime::Builder;

pub struct Runtime(tokio::runtime::Runtime);

impl iced::Executor for Runtime {
    fn new() -> io::Result<Self> {
        Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .map(Self)
    }

    fn spawn(&self, future: impl Future<Output = ()> + Send + 'static) {
        self.0.spawn(future);
    }

    fn enter<R>(&self, run: impl FnOnce() -> R) -> R {
        let _guard = self.0.enter();
        run()
    }

    fn block_on<T>(&self, future: impl Future<Output = T>) -> T {
        self.0.block_on(future)
    }
}
