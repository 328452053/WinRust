//! rust-settings: the rows of every page.
//! (split out of main.rs; shares its items through `super::*`).

use super::*;


mod devices;
mod pages;
mod system;
mod winrust_apply;
mod winrust_updates;

pub(super) use devices::{
    bars, bt_rows, display_rows, network_rows, power_rows, sound_rows, toggle_row,
};
pub(super) use pages::pages;
#[cfg(test)]
pub(super) use system::apps_rows;
pub(super) use system::{dynamic, filter_apps, menu_rows, shortcuts_rows, wu_rows};
pub(super) use winrust_apply::{run_winrust, run_winrust_apply, run_winrust_restart};
pub(super) use winrust_updates::{
    check_winrust_unelevated, maybe_auto_check_winrust, set_winrust_autoupdate,
    set_winrust_notify_only, winrust_autoupdate_on, winrust_notify_only_on, winrust_update_rows,
    winrust_version,
};

#[cfg(test)]
mod tests {
    use super::*;
    use super::pages::{core_records, cpu_text, drive_used};

    #[test]
    fn cpu_text_shows_the_counts_that_are_known() {
        assert_eq!(cpu_text("Intel Core i7", 8, 16), "Intel Core i7 (ядер: 8, логических процессоров: 16)");
        assert_eq!(cpu_text("Intel Core i7", 8, 0), "Intel Core i7 (ядер: 8)");
        assert_eq!(cpu_text("Intel Core i7", 0, 16), "Intel Core i7 (логических процессоров: 16)");
        assert_eq!(cpu_text("Intel Core i7", 0, 0), "Intel Core i7");
        assert_eq!(cpu_text("", 0, 0), "?");
    }

    #[test]
    fn core_records_count_only_processor_cores() {
        assert_eq!(core_records(&[RelationProcessorCore, RelationProcessorCore, 2, RelationProcessorCore]), 3);
        assert_eq!(core_records(&[]), 0);
    }

    #[test]
    fn drive_used_reports_the_used_share() {
        assert_eq!(drive_used(200 << 30, 500 << 30), "300.0 GB из 500.0 GB занято");
        assert_eq!(drive_used(600 << 30, 500 << 30), "0.0 GB из 500.0 GB занято");
    }
}
