//! What a command does before a signal ends it: SIGINT (Ctrl-C) and SIGTERM
//! (`kill`) run no destructor.

/// Has `last` run, told the signal's name, when SIGINT or SIGTERM comes,
/// and then ends the process with the status a shell gives one the signal
/// ended. A signal that comes once this returned finds it.
///
/// Where these cannot be waited for, and where there are none, they end the
/// process as they do any.
#[cfg(unix)]
pub fn before_end(last: impl FnOnce(&'static str) + Send + 'static) {
    use tokio::signal::unix::{SignalKind, signal};
    let (ready, is_ready) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .build()
        else {
            return;
        };
        let came = runtime.block_on(async {
            let mut interrupt = signal(SignalKind::interrupt()).ok()?;
            let mut terminate = signal(SignalKind::terminate()).ok()?;
            drop(ready);
            Some(tokio::select! {
                _ = interrupt.recv() => ("SIGINT", 128 + 2),
                _ = terminate.recv() => ("SIGTERM", 128 + 15),
            })
        });
        if let Some((name, status)) = came {
            last(name);
            std::process::exit(status);
        }
    });
    // Nothing is sent: it ends once the thread waits, or cannot.
    let _ = is_ready.recv();
}

/// Where there are no such signals, Ctrl-C ends the process as it is.
#[cfg(not(unix))]
pub fn before_end(_last: impl FnOnce(&'static str) + Send + 'static) {}
