# Rusty lyrics

Two lines of synced Spotify lyrics on the bar: the current line, and the next one dimmed below it.

![Top: the two lines on the bar. Bottom: the frame around them under the mouse, and the card above with the song and more of its lyrics](docs/preview.png)

- Point at them and they get a frame, as wide as the lyrics. Keep the mouse there and a card opens with the song and the lyrics around the current line.
- New lines scroll in, the text slides out of the tray and back into it, and a ♪ sways while nobody sings.
- After a minute of pause the text disappears until you press play.
- Clicks go through to the bar and to whatever is below the card.
- Colours, corners, font and language are the bar's.

It is installed with **topbar** and off at first. Press Alt+Space and run `Rusty lyrics: on`, `Rusty lyrics: off` or `Rusty lyrics: settings`.

| Setting | Values |
|---|---|
| `show` | `on`, `off` |
| `side` | `right` (beside the tray, or beside View Bar Spotify if that is there), `left` (the left end of the bar) |

The file is `%APPDATA%\WinRust\mods\settings\rusty-lyrics.ini`. A change takes effect at once, except that after `off` only `Rusty lyrics: on` or the next sign-in starts the program again.

## What it sends

The song comes from Windows' media controls, no Spotify account is involved. While it is on, the artist, title and length of each new song go to [LRCLIB](https://lrclib.net). While it is off, it does not run.

## Good to know

- The bar does not keep room free for the text. With very many open apps their icons can run under it, and under View Bar Spotify beside it.
- It shows on the main monitor's bar, and only on one that goes from end to end: not on a vertical bar, and not on a dock (Oxid, Dock, or a bar that fits its content).
- Windows' "Animation effects" setting turns the movement off here, too.
