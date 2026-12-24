# rust-settings

Settings app: Win+I and the bar menus open it instead of Windows Settings (so it works without Explorer). Test with
`scripts\check.ps1 -p rust-settings`; look at it with `scripts\shot-window.ps1 rust-settings out.png`.
It changes real system state (display mode, volume, Wi-Fi, services): run it only for a safe look, not to try risky pages.

The window is `main.rs` (module wiring and entry) plus `types.rs`, `state.rs`, `wndproc.rs`, and feature modules that use
documented Win32 or WinRT calls only: no `reg.exe`, no shell, no strings run as commands.

| File or directory under `src/` | What |
|---|---|
| `main.rs`, `types.rs`, `state.rs`, `wndproc.rs` | entry point and CLI helpers; shared UI/command types; `App` state and constants; main window procedure |
| `rows/` (`mod`, `devices`, `system`, `pages`, `winrust_updates`, `winrust_apply`) | row builders for every page and WinRust updater status/apply rows |
| `draw/` (`mod`, `cache`, `chrome`, `rows`, `paint`) | window painting, GDI caches, chrome/sidebar, and row rendering |
| `home/` (`mod`, `cube`, `render`), `glyphs.rs`, `scrollbar.rs` | home grid layout and `Fx` animations, 3D cube icon cache and GDI+ rendering; vector glyphs; scrollbar |
| `handlers.rs`, `input/` (`mod`, `nav`, `commands`) | window-procedure helpers; clicks, navigation, and command dispatch |
| `labels/` (`mod`, `picker`), `prompts.rs` | formatted values, `ms-settings:` routing, and dropdown picker; text prompt and Wi-Fi dialogs |
| `find.rs` | the search page: finds rows by the labels the pages have in memory, opens a result's page with the row in view |
| `sys.rs`, `look.rs`, `default_apps.rs` | registry reads/writes; WinRust style/appearance choices; default apps status |
| `display/` (`mod`, `config`, `arrange`) | resolution, refresh rate, orientation, DisplayConfig topology/DPI/HDR, and monitor arrangement |
| `audio.rs` | volume, mute, device lists (uses `winrust-common` feature `audio`) |
| `net.rs`, `wifi/` (`mod`, `profile`), `hotspot.rs`, `bt/` (`mod`, `device`) | adapters, WLAN API and XML profiles, mobile hotspot, Bluetooth radios/pairing/audio |
| `power.rs`, `power_mode.rs`, `disk.rs` | battery, power plan, lid/timeout actions; power mode row; drive info and free space |
| `security/` (`mod`, `ops`, `wmi`, `defender`, `status`, `cards`, `icons`, `paint`, `rows`), `wu.rs` | Security Center, WMI/Defender CLI, security page cards/painting/rows; Windows Update Agent |
| `wall.rs` | a solid color as the wallpaper; keeping a picture as the wallpaper |
| `live/` (`mod`, `engine`) | local video wallpapers and Wallpaper Engine Workshop integration (played by `plugins/rs-wallpaper`) |
| `ext/` (`mod`, `proxy_vpn`, `cleanup`, `night`, `apps`), `menu.rs` | proxy, VPN, disk cleanup, night light, installed apps; right-click menu extensions |

A page that has no own implementation opens Windows' Settings page (`common::settings`), which works only while Explorer is the shell.
