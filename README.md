# ScreenHop

A small button on every window's title bar. Click it and the window goes to your other screen, just as it was.

![The button, to the left of minimize](docs/button.png)

- A maximized window stays maximized, a snapped half stays the same half, and a normal window keeps its size and place.
- When you un-maximize it, it stays on the new screen.
- Dialogs and panels that belong to the window move with it.
- With three or more screens, each click goes to the next one.
- It works on apps that draw their own title bar too, such as Chrome and File Explorer.
- The button turns white or dark to suit the title bar.

It is one file of about 650 KB. It doesn't go online or collect anything.

## Install

You need 64-bit Windows 11 and at least two screens.

1. Download [ScreenHop.zip](https://github.com/Shimeee/ScreenHop/releases/latest/download/ScreenHop.zip) and unzip it to a folder you want to keep it in.
2. Open `ScreenHop.exe`. It isn't signed, so Windows may show a warning: choose **More info**, then **Run anyway**.
3. Right-click its icon next to the clock and choose **Start with Windows**.
4. To get the button on programs that run as administrator too, choose **Also work on administrator windows** there. Windows asks for your approval once.

To remove it, untick **Also work on administrator windows** and **Start with Windows**, choose **Exit**, and delete the folder.

## Good to know

- Windows only lets a program move administrator windows when it runs as administrator itself. So that option puts a copy of ScreenHop in Program Files, where other programs can't change it, and adds a scheduled task named ScreenHop that starts it. Unticking the option removes both. Your own account has to be an administrator.
- Full screen games and videos have no title bar, so no button. Windows' own shortcut **Win + Shift + →** may work there.
- Nothing is injected into other programs. The buttons are ScreenHop's own small windows that follow the title bars.
- If an app doesn't tell Windows where its title bar is, ScreenHop takes a picture of the top of that window, in memory only, to find an empty spot for the button.

## Build

Install [Rust](https://rustup.rs) with the Visual Studio C++ tools, then:

```powershell
cargo build --release
```

| File | What it does |
|---|---|
| `src/main.rs` | Follows open windows and keeps a button on each |
| `src/slot.rs`, `src/eye.rs` | Find a free place on the title bar |
| `src/button.rs`, `src/glyph.rs` | Draw the button |
| `src/mover.rs` | Moves the window |
| `src/tray.rs` | The icon next to the clock |
| `src/admin.rs` | The option for administrator windows |

`tests/windows.ps1` opens test windows and `tests/clicks.ps1` clicks their buttons with the real mouse. `tests/admin.ps1` checks the administrator option.

## License

MIT
