use std::env;
use std::sync::Once;

use crate::{Category, Level};

const ENV_NONE: &str = "-";
const EXE_UNAVAILABLE: &str = "<unavailable>";

static RUN_HEADER: Once = Once::new();

pub fn run_header(subsystem: &str) {
    if !Category::Lifecycle.is_enabled(Level::Info) {
        return;
    }
    RUN_HEADER.call_once(|| {
        let pid = std::process::id();
        let exe = exe_path();
        let env = environment();
        crate::info!(
            Lifecycle,
            "run start subsystem={} pid={} exe={} env=[{}]",
            subsystem,
            pid,
            exe,
            env
        );
    });
}

fn exe_path() -> String {
    env::current_exe().map_or_else(
        |_| String::from(EXE_UNAVAILABLE),
        |path| path.display().to_string(),
    )
}

fn environment() -> String {
    env::var_os(crate::filter::LOG_FILTER_ENV).map_or_else(
        || String::from(ENV_NONE),
        |value| {
            format!(
                "{}={}",
                crate::filter::LOG_FILTER_ENV,
                value.to_string_lossy()
            )
        },
    )
}
