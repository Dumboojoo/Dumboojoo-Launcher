//! One log file per user, without private data.

use std::panic;

use tauri::{Runtime, plugin::TauriPlugin};
use tauri_plugin_log::{Builder, RotationStrategy, Target, TargetKind, TimezoneStrategy};

use crate::errors::redact;

pub const FILE_NAME: &str = "launcher.log";

pub fn plugin<R: Runtime>() -> TauriPlugin<R> {
    let mut targets = vec![Target::new(TargetKind::LogDir {
        file_name: Some(FILE_NAME.trim_end_matches(".log").into()),
    })];
    if cfg!(debug_assertions) {
        targets.push(Target::new(TargetKind::Stderr));
    }
    Builder::new()
        .targets(targets)
        .level(log::LevelFilter::Info)
        .max_file_size(1_000_000)
        .rotation_strategy(RotationStrategy::KeepOne)
        .format(|out, message, record| {
            out.finish(format_args!(
                "{} {:5} {}",
                TimezoneStrategy::UseUtc.get_now(),
                record.level(),
                redact(&message.to_string())
            ));
        })
        .build()
}

/// Writes down where a bug happened before the normal handling continues.
pub fn log_panics() {
    let default = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        log::error!("Internal error: {info}");
        default(info);
    }));
}
