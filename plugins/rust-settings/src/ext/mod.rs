//! Proxy, VPN, disk cleanup, Night Light, and installed programs helpers.

mod apps;
mod cleanup;
mod night;
mod proxy_vpn;
mod sched;

pub use apps::{App, programs, uninstall};
pub use cleanup::{TEMP_BYTES, bin_text, clean_temp, empty_bin, measure_bin, measure_temp, temp_text};
pub use night::{NIGHT_STEPS, night_helper, night_kelvin, night_text, set_night};
pub use proxy_vpn::{
    INET, Vpn, dial, hang_up, pac_text, proxy_changed, proxy_text, set_proxy, valid_pac,
    valid_proxy, vpns,
};
pub use sched::{schedule_text, submit_schedule};

pub(super) fn utf16(s: &[u16]) -> String {
    let n = s.iter().position(|&c| c == 0).unwrap_or(s.len());
    String::from_utf16_lossy(&s[..n])
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::apps::{expand, icon_spec, packed_guid, split_uninstall_cmd, uninstaller_exe};
    use super::cleanup::{clean_dir, dir_bytes};
    use super::night::{Base, calibrated, gains, neutral, ramp, ramp_toward};
    use std::time::Duration;

    #[test]
    fn proxy_and_pac_addresses_are_checked() {
        assert!(valid_proxy("") && valid_proxy("proxy.corp:8080") && valid_proxy("http=a:1;https=b:2"));
        assert!(!valid_proxy("a b") && !valid_proxy("a\"b"));
        assert!(valid_pac("") && valid_pac("http://x/proxy.pac") && valid_pac("FILE://C:/p.pac"));
        assert!(!valid_pac("ftp://x") && !valid_pac("proxy.pac"));
    }

    #[test]
    fn night_light_keeps_the_calibration() {
        let mut r = neutral();
        r[2][255] = 60000;
        assert_eq!(calibrated(&r, &ramp(0))[2][255], 60000);
        assert!(calibrated(&r, &ramp(2500))[2][255] < 60000);
        let back = Base::parse(&Base(vec![([7; 32], r)]).bytes());
        assert!(back.0 == vec![([7; 32], r)]);
    }

    #[test]
    fn warmer_light_cuts_blue_first() {
        let (w, n) = (gains(6500), gains(3600));
        assert!(w.iter().all(|&g| g > 0.95));
        assert!(n[0] > 0.99 && n[2] < n[1] && n[1] < n[0] && n[2] > 0.4); // never so dark that Windows refuses the ramp
        let r = ramp(3600);
        assert_eq!(r[0][0], 0);
        assert_eq!(r[0][255], 65535);
        assert!(r[2][255] < r[0][255]);
        assert_eq!(ramp(0)[2][255], 65535);
        // part of the way: between neutral and the full filter
        let (full, half) = (ramp(2500)[2][255], ramp_toward(2500, 0.5)[2][255]);
        assert!(full < half && half < 65535);
        assert_eq!(ramp_toward(2500, 0.0)[2][255], 65535);
        assert_eq!(ramp_toward(2500, 1.0), ramp(2500));
    }

    #[test]
    fn cleaning_removes_old_files_and_empty_folders_and_counts_them() {
        let d = std::env::temp_dir().join(format!("rs-clean-test-{}", std::process::id()));
        std::fs::create_dir_all(d.join("sub/deeper")).unwrap();
        std::fs::write(d.join("a.tmp"), [0u8; 10]).unwrap();
        std::fs::write(d.join("sub/deeper/b.tmp"), [0u8; 5]).unwrap();
        assert_eq!(dir_bytes(&d, Duration::from_secs(3600)), 0); // too new for a real clean
        assert_eq!(dir_bytes(&d, Duration::ZERO), 15);
        assert_eq!(clean_dir(&d, Duration::ZERO), (15, 2));
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 0);
        std::fs::remove_dir(&d).unwrap();
    }

    #[test]
    fn program_icons_are_read_like_windows_list() {
        let s = |p: &str, i| Some((p.to_string(), i));
        assert_eq!(icon_spec(r"C:\Apps\a.exe"), s(r"C:\Apps\a.exe", 0));
        assert_eq!(icon_spec(r"C:\Apps\a.exe,3"), s(r"C:\Apps\a.exe", 3));
        assert_eq!(icon_spec(r#""C:\Program Files\b\b.exe",-101"#), s(r"C:\Program Files\b\b.exe", -101));
        assert_eq!(icon_spec(r#""C:\Program Files\b\b.ico""#), s(r"C:\Program Files\b\b.ico", 0));
        assert_eq!(icon_spec(r"C:\a,b\c.ico"), s(r"C:\a,b\c.ico", 0)); // a comma in a folder name is no index
        assert_eq!(icon_spec(r"%RS_ICON_TEST_UNSET%\x.ico"), s(r"%RS_ICON_TEST_UNSET%\x.ico", 0));
        assert_eq!(icon_spec(r#""C:\Apps\a.exe,2""#), s(r"C:\Apps\a.exe", 2)); // the index inside the quotes
        assert_eq!(icon_spec("  "), None);
        assert!(!expand("%SystemRoot%").contains('%'));
    }

    #[test]
    fn the_uninstaller_icon_is_used_only_for_its_own_exe() {
        assert_eq!(uninstaller_exe(r#""C:\Program Files\EqualizerAPO\Uninstall.exe""#).as_deref(), Some(r"C:\Program Files\EqualizerAPO\Uninstall.exe"));
        assert_eq!(uninstaller_exe(r"C:\Apps\x\unins000.EXE /SILENT").as_deref(), Some(r"C:\Apps\x\unins000.EXE"));
        assert_eq!(uninstaller_exe("MsiExec.exe /X{1D8E6291-B0D5-35EC-8441-6616F567A0F7}"), None);
        assert_eq!(uninstaller_exe(r"rundll32.exe C:\x.dll,Uninstall"), None);
        assert_eq!(uninstaller_exe("uninstall"), None);
    }

    #[test]
    fn split_uninstall_cmd_handles_quotes_spaces_and_unicode() {
        assert_eq!(
            split_uninstall_cmd(r#"  "C:\Program Files\App\unins000.exe" /VERYSILENT /NORESTART  "#),
            (r"C:\Program Files\App\unins000.exe".to_string(), "/VERYSILENT /NORESTART".to_string())
        );
        assert_eq!(
            split_uninstall_cmd(r"C:\Program Files\App\unins000.exe /SILENT"),
            (r"C:\Program Files\App\unins000.exe".to_string(), "/SILENT".to_string())
        );
        assert_eq!(
            split_uninstall_cmd("msiexec.exe /X{90120000-0030-0000-0000-0000000FF1CE}"),
            ("msiexec.exe".to_string(), "/X{90120000-0030-0000-0000-0000000FF1CE}".to_string())
        );
        assert_eq!(
            split_uninstall_cmd("C:\\Users\\\u{0130}lker\\App\\uninstall.EXE /q"),
            ("C:\\Users\\\u{0130}lker\\App\\uninstall.EXE".to_string(), "/q".to_string())
        );
        assert_eq!(
            split_uninstall_cmd(r"C:\Tools\uninstall.exe"),
            (r"C:\Tools\uninstall.exe".to_string(), String::new())
        );
    }

    #[test]
    fn msi_product_codes_pack_like_windows_installer() {
        assert_eq!(packed_guid("{90120000-0030-0000-0000-0000000FF1CE}").as_deref(), Some("00002109030000000000000000F01FEC"));
        assert_eq!(packed_guid("WinRust"), None);
        assert_eq!(packed_guid("{90120000-0030-0000-0000-0000000FF1C}"), None);
    }
}

#[cfg(test)]
mod live {
    use super::*;
    use super::cleanup::bin_bytes;

    #[test]
    #[ignore] // prints this machine's VPNs, programs and proxy: cargo test -p rust-settings live -- --ignored --nocapture
    fn print_system() {
        println!("vpns: {:?}", vpns());
        println!("proxy: {} | pac: {}", proxy_text(), pac_text());
        println!("programs: {}", programs().len());
        println!("bin: {} bytes, night: {}", bin_bytes(), night_text());
    }
}

#[cfg(test)]
mod bin_tests {
    use super::cleanup::{BIN_BUSY, BIN_UNSET, begin_bin, finish_bin, format_bin};
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    #[test]
    fn measure_runs_once_and_does_not_overwrite_emptied_bin() {
        let slot = AtomicU64::new(BIN_UNSET);
        assert!(begin_bin(&slot));
        assert!(!begin_bin(&slot), "already measuring");
        assert!(finish_bin(&slot, 4096));
        assert_eq!(slot.load(Relaxed), 4096);
        assert!(!begin_bin(&slot), "already cached");

        // emptying while a slow query is in flight wins over the stale result
        let raced = AtomicU64::new(BIN_UNSET);
        assert!(begin_bin(&raced));
        raced.store(0, Relaxed);
        assert!(!finish_bin(&raced, 999_999));
        assert_eq!(raced.load(Relaxed), 0);
        assert!(!begin_bin(&raced), "emptied bin stays cached at 0");
    }

    #[test]
    fn bin_label_matches_sentinel_and_size_states() {
        assert_eq!(format_bin(BIN_UNSET), "считаю…");
        assert_eq!(format_bin(BIN_BUSY), "считаю…");
        assert_eq!(format_bin(0), "пуста");
        assert_eq!(format_bin(2048), crate::power::size(2048));
    }
}
