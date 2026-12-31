use std::sync::Mutex;

static WARNINGS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Collects the warnings, and writes the records that `RUST_LOG` asks for.
///
/// A process can only have one logger, so tests that need either of them share this one.
struct TestLogger(env_logger::Logger);

impl log::Log for TestLogger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() == log::Level::Warn || self.0.enabled(metadata)
    }

    fn log(&self, record: &log::Record) {
        if record.level() == log::Level::Warn {
            WARNINGS.lock().unwrap().push(record.args().to_string());
        }
        self.0.log(record);
    }

    fn flush(&self) {
        self.0.flush();
    }
}

pub fn init_log() {
    static INIT: std::sync::Once = std::sync::Once::new();

    // Concurrent tests wait here until the maximum level is set too.
    INIT.call_once(|| {
        let logger =
            env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("off"))
                .build();
        log::set_max_level(logger.filter().max(log::LevelFilter::Warn));
        log::set_boxed_logger(Box::new(TestLogger(logger))).unwrap();
    });
}

/// Returns the warnings that contain `text` and were logged since [`init_log`].
///
/// Tests of the same process share the warnings, so `text` has to be specific to the test.
pub fn collected_warnings(text: &str) -> Vec<String> {
    WARNINGS
        .lock()
        .unwrap()
        .iter()
        .filter(|message| message.contains(text))
        .cloned()
        .collect()
}
