# m720ctl

[![CI](https://github.com/TaufiqHdyt/m720ctl/actions/workflows/ci.yml/badge.svg)](https://github.com/TaufiqHdyt/m720ctl/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

A small replacement for Logi Options for a **Logitech M720 Triathlon paired over
Bluetooth**, on **Apple Silicon macOS**. It does four things:

1. **Shift + scroll wheel → horizontal scroll**
2. **Wheel tilt left/right → Desktop Left / Desktop Right** (back/forward
   buttons keep working normally); optional button remapping, e.g. Mission Control
3. **Natural scrolling off for the mouse wheel** (configurable), while the
   trackpad keeps the system setting
4. Runs in the background as a **launchd login agent**

It doesn't talk to the mouse over HID++. macOS already delivers the M720's
wheel and buttons as normal input events, and m720ctl rewrites them with one
`CGEventTap`. It is about 1,200 lines of Rust, tests included, and uses no private APIs.

It does **not** do device filtering. The rewrite applies to any mouse's wheel
tilt, and extra buttons. Trackpad and Magic Mouse scrolling are left alone because
they send continuous scroll events, which m720ctl skips. Battery, SmartShift,
DPI, Flow, gestures, and cloud features are not included.

## Quick start

```sh
git clone https://github.com/TaufiqHdyt/m720ctl.git
cd m720ctl
./dist/install.sh
```

On macOS 27.3 or later, review **System Settings → Privacy & Security →
System & App Protection Override** for `m720ctl`. See [step 3](#3-install-as-a-login-agent)
for permission scope and earlier macOS versions.

## Requirements

- Apple Silicon Mac, Rust toolchain (`cargo`)
- Logi Options **not running** (quit it, or remove its login item). If both run,
  both react to the same buttons and scroll events.
- Mission Control shortcuts turned on (they are by default): System Settings →
  Keyboard → Keyboard Shortcuts → Mission Control → *Mission Control* (⌃↑),
  *Move left a space* (⌃←), *Move right a space* (⌃→). m720ctl presses these
  shortcuts for you.

## 1. Find your button numbers

macOS numbers mouse buttons 0 = left, 1 = right, 2 = middle, 3 = back,
4 = forward. The M720's thumb **gesture button** has no fixed number, so check
what it sends first:

```sh
cargo build --release
./target/release/m720ctl --watch
```

`--watch` only listens. If macOS denies listening access, check **Input
Monitoring** for your terminal app in System Settings → Privacy & Security,
then restart the terminal. This mode prints keycodes too, so stop it with
Ctrl-C before typing anything sensitive. Click every button and scroll with
and without Shift.
You'll see lines like:

```
OtherMouseDown  button=3  flags=[]
ScrollWheel  line(v=-1, h=0)  point(v=-10, h=0)  continuous=0  flags=[shift]
```

If the gesture button shows up as `OtherMouseDown button=N`, map `N` in the
config. If it shows up as **key events** (some Logitech mice send a keyboard
shortcut when no Logitech software is running) or **shows nothing**, m720ctl
can't remap it. In that case, put Mission Control on another button such as
middle (`"2"`), or see *Limitations*.

## 2. Configure (optional)

Defaults: Shift+scroll on; wheel tilt left → Desktop Left, tilt right →
Desktop Right; no buttons remapped (back/forward stay back/forward). A tilt
switches once even if held; repeats closer than `tilt_cooldown_ms` (300) are
ignored. If the tilt directions feel swapped, swap `tilt_left`/`tilt_right`.
To change anything:

```sh
mkdir -p ~/.config/m720ctl
cp dist/config.example.toml ~/.config/m720ctl/config.toml
# edit, e.g. add:  "5" = "mission_control"
./target/release/m720ctl --print-config    # check the result
```

Actions: `mission_control`, `app_expose`, `desktop_left`, `desktop_right`,
`none` (blocks the button). A mapped button's press, release, and drag events
are all blocked, so apps never see that button.

## 3. Install as a login agent

```sh
./dist/install.sh
```

The installer builds and signs `~/.local/bin/m720ctl`, installs
`~/Library/LaunchAgents/com.user.m720ctl.plist`, and starts the agent.
If the latest startup logged `event tap active`, keep your existing permissions.

The agent changes or blocks mouse events and sends Control + arrow shortcuts.
For this, macOS checks CoreGraphics event-posting access. If the agent cannot
start, go to **System Settings → Privacy & Security** and select the pane for
your macOS version, even if no prompt appeared.

| macOS | Pane for remapping |
|---|---|
| 27.3 and later | System & App Protection Override |
| 27.0–27.2 | Device Control and Data Access |
| Earlier | Accessibility |

Click **+** and select **m720ctl** under **Recently Requested** if available.
Otherwise use the app picker and press ⌘⇧G to enter `~/.local/bin/m720ctl`.
For the login agent, select the installed binary. Running the program from a
terminal may attribute the request to the terminal instead.

On 27.3, **Choose Apps** limits control to selected apps. That scope may
prevent m720ctl from installing its session-wide event tap. A full override
allows much broader control of your Mac, including access to sensitive data.
Only consider it if you trust the installed build and want global remapping.
See [Apple’s explanation of the choices](https://support.apple.com/en-us/149699).
m720ctl does not need Full Disk Access. Input Monitoring alone allows
`--watch` but cannot authorize remapping.

The agent retries about every 10 seconds if the tap cannot start. Each retry
uses a fresh process to pick up permission changes without repeated prompts.

Check that it's running:

```sh
launchctl print gui/$(id -u)/com.user.m720ctl | grep state
tail -f ~/Library/Logs/m720ctl.log     # "event tap active" = working
```

If the log says `post_events=false`, check the pane above. If it says
`post_events=true` but the tap failed, check the scope of the grant and
whether you are logged in to a graphical session.
For a terminal run, `./target/release/m720ctl --check-permissions` reports
posting and listening access without prompting. It checks the current
process only. Use the log to diagnose the login agent.

The log is trimmed to its newest 256 KB at startup once it passes 1 MB.

After a config change, restart it with
`launchctl kickstart -k gui/$(id -u)/com.user.m720ctl`.

### Permissions after rebuilding

By default the binary is **ad-hoc signed**. macOS ties an ad-hoc binary's
permission grant to the exact build, so if a changed build loses access,
remove its stale `m720ctl` entry with `−` and add the installed copy again. Re-running
`install.sh` on an unchanged build keeps the existing grant (signing is
deterministic, and the script skips the copy). To keep the grant across
rebuilds, sign with a real identity from your keychain. Replace the example
identity with the exact name or hash printed by `security find-identity`.

```sh
security find-identity -v -p codesigning
M720CTL_SIGN_IDENTITY="Apple Development: Your Name (TEAMID)" ./dist/install.sh
codesign --verify --strict ~/.local/bin/m720ctl
```

## Uninstall

```sh
./dist/uninstall.sh
```

This removes the agent and the binary. Your config, the log file, and the
permission entries stay; the script tells you where they are.

## How it works

| File | Role |
|---|---|
| `src/main.rs` | Argument parsing; waits for permissions; starts the tap |
| `src/tap.rs` | Active tap (session level) + `--watch` listen-only tap; turns the tap back on if macOS disables it |
| `src/scroll.rs` | Passes continuous scroll through, dispatches native horizontal wheel events, and rewrites Shift + wheel |
| `src/natural.rs` | Mouse-wheel scroll direction (`natural_scroll`): undoes or applies the system's natural-scrolling inversion on discrete wheel events, using the event's own "inverted" flag (field 137) |
| `src/tilt.rs` | Recognizes wheel tilt (discrete horizontal scroll, no Shift) and fires once per tilt |
| `src/buttons.rs` | `OtherMouse*` + button number → pass / block / run action |
| `src/actions.rs` | Sends ⌃+arrow key presses (with the fn/numpad flags a real arrow key carries) at the HID level |
| `src/config.rs` | Defaults + `~/.config/m720ctl/config.toml` |
| `src/permissions.rs` | CoreGraphics event posting and listening checks and prompts |

Shift is removed from rewritten scroll events. Otherwise apps that already
turn Shift+scroll sideways would swap the axes back. By default, scrolls with
Cmd, Ctrl, or Opt held together with Shift are passed through unchanged
(`shift_only`).

## Background

`docs/` has notes from reverse engineering Logi Options' `LogiMgrDaemon`
(static analysis only): `REPORT.md` covers the app's architecture,
`device.md` covers how it talks to devices over HID++.

## Limitations

- **Gesture button.** If `--watch` doesn't show it as a mouse button, it is
  only reachable through Logitech's HID++ protocol: the device's reprogrammable
  controls feature, `0x1B04`, which can divert the button to software (see
  `docs/device.md`). That path isn't implemented.
- **Not limited to the M720.** Any other wheel mouse's Shift+scroll, tilt /
  horizontal wheel, and extra buttons are rewritten too.
- **Horizontal scrolling only via Shift + wheel.** Every other sideways scroll
  from a mouse is blocked (`horizontal_only_with_shift`, on by default): plain
  tilt switches desktops, Shift + tilt does nothing. Trackpad and Magic Mouse
  scrolling are not affected.
- **Secure input.** While a password field has focus, macOS may pause the
  tap. m720ctl turns it back on automatically.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Changes are listed in
[CHANGELOG.md](CHANGELOG.md). Report security problems privately as described in
[SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE).

m720ctl is an independent project. It is not affiliated with, endorsed by, or
supported by Logitech. Logitech, Logi, and M720 Triathlon are trademarks of
Logitech. The notes in `docs/` come from static analysis of software installed
on the author's own Mac, done for interoperability; they contain no Logitech
binaries or source code.
