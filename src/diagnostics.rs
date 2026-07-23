//! Developer-facing diagnostics emitted during widget construction.

/// Emit a `tracing::warn!` at most once per call site for the lifetime of the
/// process.
///
/// Widget `build()` methods run on every reactive rebuild — a mis-wired widget
/// inside an animating view is reconstructed many times a second. A bare
/// `tracing::warn!` in that path would repeat the same line every frame and
/// bury the terminal. This macro guards the warning behind a per-call-site
/// `AtomicBool`, so each construction-time diagnostic surfaces exactly once no
/// matter how often the widget rebuilds.
///
/// The dedup is per source location, not per message: two distinct mis-wired
/// call sites each warn once, which is what a developer wants when tracking
/// down more than one.
macro_rules! warn_once {
    ($($arg:tt)*) => {{
        static WARNED: ::std::sync::atomic::AtomicBool =
            ::std::sync::atomic::AtomicBool::new(false);
        if WARNED
            .compare_exchange(
                false,
                true,
                ::std::sync::atomic::Ordering::Relaxed,
                ::std::sync::atomic::Ordering::Relaxed,
            )
            .is_ok()
        {
            ::tracing::warn!($($arg)*);
        }
    }};
}

pub(crate) use warn_once;

#[cfg(test)]
mod tests {
    use std::io::{self, Write};
    use std::sync::{Arc, Mutex};
    use tracing_subscriber::fmt::MakeWriter;

    #[derive(Clone, Default)]
    struct CaptureWriter(Arc<Mutex<Vec<u8>>>);

    impl Write for CaptureWriter {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl<'a> MakeWriter<'a> for CaptureWriter {
        type Writer = CaptureWriter;
        fn make_writer(&'a self) -> Self::Writer {
            self.clone()
        }
    }

    #[test]
    fn warn_once_emits_exactly_once_per_site() {
        let buf = Arc::new(Mutex::new(Vec::new()));
        let subscriber = tracing_subscriber::fmt()
            .with_writer(CaptureWriter(buf.clone()))
            .with_max_level(tracing::Level::WARN)
            .without_time()
            .finish();

        tracing::subscriber::with_default(subscriber, || {
            for _ in 0..10 {
                warn_once!("dedup-canary: this must appear once");
            }
        });

        let output = String::from_utf8(buf.lock().unwrap().clone()).unwrap();
        let hits = output.matches("dedup-canary").count();
        assert_eq!(hits, 1, "warn_once! emitted {hits} times, expected 1");
    }
}
