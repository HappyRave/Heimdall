use log::LevelFilter;
use tauri::{Wry, plugin::TauriPlugin};
use tauri_plugin_log::{Builder, RotationStrategy, TimezoneStrategy};

/// The log target for lines the Python car service writes.
pub const CAR_SERVICE: &str = "car_service";
/// One full file is kept next to the current one, so logs take at most twice this.
const MAX_FILE_BYTES: u128 = 1_000_000;
const VIN_LEN: usize = 17;

/// Writes the app's messages to the console and to a file in the app's log folder. Libraries
/// only get their warnings in.
pub fn plugin() -> TauriPlugin<Wry> {
    Builder::new()
        .timezone_strategy(TimezoneStrategy::UseLocal)
        .rotation_strategy(RotationStrategy::KeepSome(1))
        .max_file_size(MAX_FILE_BYTES)
        .level(LevelFilter::Warn)
        .level_for("heimdall_lib", LevelFilter::Info)
        .level_for(CAR_SERVICE, LevelFilter::Info)
        .format(|out, message, record| {
            out.finish(format_args!(
                "{} {} {}: {}",
                jiff::ZonedDateTime::now().strftime("%F %T"),
                record.level(),
                record.target(),
                hide_vins(&message.to_string())
            ));
        })
        .build()
}

/// Logs a panic before the app goes down with it.
pub fn log_panics() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        log::error!("{panic}");
        default(panic);
    }));
}

/// Replaces anything shaped like a car's VIN, so a log can be shared.
fn hide_vins(text: &str) -> String {
    text.split_inclusive(|c: char| !c.is_ascii_alphanumeric())
        .map(|piece| {
            let word = piece.trim_end_matches(|c: char| !c.is_ascii_alphanumeric());
            if is_vin(word) {
                piece.replace(word, "<VIN>")
            } else {
                piece.to_string()
            }
        })
        .collect()
}

fn is_vin(word: &str) -> bool {
    word.len() == VIN_LEN
        && word
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        && word.bytes().any(|b| b.is_ascii_uppercase())
        && word.bytes().any(|b| b.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vin_is_hidden_wherever_it_stands() {
        assert_eq!(
            hide_vins("GetMyCars vin=YSMTEST0000000001: no car"),
            "GetMyCars vin=<VIN>: no car"
        );
        assert_eq!(
            hide_vins("Vehicle not found: YSMTEST0000000001"),
            "Vehicle not found: <VIN>"
        );
    }

    #[test]
    fn other_text_is_left_alone() {
        for text in [
            "",
            "Can't reach Polestar (température…). Trying again in 5 s.",
            "DEADLINEEXCEEDEDX 12345678901234567",
            "YSMTEST00000000012",
        ] {
            assert_eq!(hide_vins(text), text);
        }
    }
}
