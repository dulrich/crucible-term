# Changelog

All notable changes to crucible-term are recorded here, in the [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) style.

crucible-term uses semantic versioning. Before 1.0, a breaking change or a new feature bumps the minor version; anything else bumps the patch. Releases up to 0.8.0 could ship a feature as a patch.

## 0.8.1 — 2026-12-27

### Fixed

- The terminal no longer claims image protocols it does not paint. DA1 (`CSI c`) drops the sixel bit from rio-vt's reply, and XTGETTCAP answers `sixel`, `iterm2` and `TK`/`kitty` as not-found. Viewers that probe before drawing (`timg` probes DA1 for the sixel bit) now fall back to block or symbol output instead of emitting graphics data the renderer discards, so an image is on screen rather than blank. Painting sixel and kitty graphics is roadmap WP-5.

## 0.8.0 — 2026-11-27

Windowless sessions: the daemon can start and hold a keyed session with no display, for resident agents started by a systemd user unit. A minor bump: new commands and wire messages.

### Added

- `cterm new [--key KEY] [--working-directory DIR] [-o KEY=VAL]... [--title T] [-e CMD [ARG]...]` starts a session in the per-user daemon with no window and no display, and prints its key. With `--key` of a live session it starts nothing (exit 4), the atomic "start unless live". Exit status: 0 started, 1 refused, 2 usage, 3 daemon unreachable or older than 0.8.0, 4 key already live.
- `cterm has [HOST:]SESSION` exits 0 when the session is live and 1 when not; 3 when the daemon is unreachable or too old; 255 when ssh cannot be started.
- Wire messages `New` (tag 17) and `Has` (tag 18); the protocol version stays 3, and a daemon older than 0.8.0 drops the connection on them (the client says to restart `cterm.service`).

### Changed

- A windowless session is exempt from `detached-timeout` and never gets a window; it lists as `detached` in `cterm ls`.
- The version rule is restated as semver before 1.0: a breaking change or a new feature bumps the minor, a fix bumps the patch.

## 0.7.0 — 2026-11-26

Attach: a session of the per-user daemon can be viewed and typed into from any terminal, locally or over ssh. A minor bump: new commands and a changed default.

### Added

- `cterm ls [HOST]`, `cterm attach [HOST:]SESSION` and `cterm kill [HOST:]SESSION`. `HOST` forms run through ssh and need `cterm` on the far non-interactive PATH.
- Config key `attach-prefix` (default `C-\`): the prefix then `d` detaches, the prefix twice sends one literal prefix.
- Daemon viewers: connections that attach to a session, receive frames rendered for their own size, and send input and resizes; the latest active viewer sizes the session. A stalled viewer skips frames and is dropped after 30 s undrained.
- The G4 measurement harness `scripts/g4/` (first frame, bytes, input echo and a stalled viewer, from outside the viewer's PTY).

### Changed

- `detached-timeout` now defaults to 0 (never close a detached session); an attached viewer cancels the clock.
- The wire protocol stays version 3 and gains attach messages, so 0.6 windows and daemons keep serving each other; a 0.6.0 daemon does not know attach, and `cterm attach` against one says the daemon must be restarted (a plain deploy never restarts a running daemon).
- A window whose session a viewer sized shows the grid from its top-left corner, clipped or with a blank margin; a key press, paste or pointer press in the window takes the size back.

### Fixed

- The deploy's cutover installs the units and runs `daemon-reload` before the SIGTERM to the legacy daemon and enables the socket after it exits, so a window respawned in the gap can no longer start a second legacy daemon.
- A keyed session whose record lock another daemon held at open is no longer left unpersisted: the daemon retries the claim every 3 s and captures the live session once it owns the record.

## 0.6.0 — 2026-11-25

The daemon becomes a systemd user service, so sessions live outside every login session. This is a breaking change: a 0.6 client cannot reach a 0.5 daemon (other socket, other wire version), and clients no longer start the daemon themselves by default.

### Changed

- One daemon serves the user, not one per display. Its socket is `$XDG_RUNTIME_DIR/cterm/daemon.sock` in a `0700` directory; `WAYLAND_DISPLAY` plays no part in the path, so an ssh login reaches the same socket.
- The daemon starts with no Wayland connection. A client's `open` names the display it came from (wire protocol version 3) and the daemon connects there; an `open` from a different display than the one it serves is refused with `other-display`, and that client runs standalone.
- `cterm daemon` uses a listener passed by systemd socket activation when there is one, and otherwise binds the path itself. A service-started daemon logs to the journal (`journalctl --user -u cterm`), not `daemon.log`.
- The deploy refuses a host while a legacy `cterm daemon` is running outside `cterm.service`, and on a clean host also installs the units, enables `cterm.socket` and enables linger.

### Added

- User units `share/systemd/cterm.socket` and `cterm.service`. The service keeps running across logout (with linger), stops the daemon before its shells so records are saved, and survives one OOM-killed shell.
- Config key `daemon-start`: `"service"` (default) only connects to the socket; `"spawn"` keeps the old behaviour, where the client starts `cterm daemon` itself when nothing listens (nested harnesses, hosts without the unit).
- The deploy script gains `--cutover <host>`, which stops a legacy daemon and switches the host to the service in one step that survives the death of its own terminal, and `--check <host>`, a read-only check that the host runs the service daemon with the socket active and linger on.

## 0.5.2 — 2026-11-13

### Added

- Config `include "<path>"`: reads another config file in place (leading `~` is `$HOME`, otherwise relative to the including file's directory; later keys win; nesting up to depth 4; a missing or malformed included file warns and is skipped).

## 0.5.1 — 2026-11-09

### Changed

- The deploy builds every host on the deploying machine with that host's `target-cpu` (host-a native, host-b broadwell, du-c300 silvermont) and ships `cterm` and its desktop entry over ssh, so a target needs no checkout and no cargo. The staged `cterm --build` must pass on the target before anything is installed. `all` now covers du-c300 and continues past a failed host.

## 0.5.0 — 2026-11-07

### Added

- Durable scrollback, off by default. With `scrollback-persist #true` the daemon keeps each session's history (the last `persist-lines` rows plus the screen, default 2000) in a 0600 file under `$XDG_STATE_HOME/crucible-term/sessions/`, written atomically. When CDE restores a keyed window after a reboot, the saved history is shown above the new child, such as the `crucible resume` banner. A window closed for real deletes its record, and records older than `persist-days` (default 14) are swept at startup. While the alternate screen is active, the last primary-screen record stands.
- The daemon saves every live session on SIGTERM and SIGHUP, then exits 0.
- `scripts/g3/g3.sh reboot` models a reboot: the daemon is stopped, the shells die, and the restored windows must show the saved history. The kill leg now checks record replay too.

### Fixed

- The PTY child resets its signal mask and dispositions before exec, so the shell no longer inherits the SIGTERM and SIGHUP block the daemon holds for its signalfd.

## 0.4.4 — 2026-11-06

### Fixed

- A CDE quit no longer hangs, and the shells survive it. Once a window is open, the cterm thin client stops holding the stdout and stderr it inherited from the compositor. It now sends stdout to `/dev/null` and stderr to the daemon log. A thin client outlives its compositor by design, and a launcher that waits on the compositor's output pipe (`cde.sh`'s `| tee` before crucible-dev-env `5e2fad3`) waited for every client too. That hung the logout until Ctrl+C, and Ctrl+C closed every session.

### Added

- `scripts/g3/g3.sh logout` models the launcher pipe. The compositor's output goes into a FIFO, and the new `eof` assertion requires EOF within 5 s of the quit while the thin clients are still alive.

## 0.4.3 — 2026-11-06

### Added

- A pointer cursor. cterm used to set none, so compositors drew their own placeholder over its windows. It now asks for an I-beam over the window, an arrow while the application has mouse reporting on (Shift held brings the I-beam back), and whatever shape the application requests with OSC 22. The shape goes through `wp_cursor_shape_manager_v1` when the compositor offers it (CDE 0.4.9 and later); otherwise cterm draws it from the system XCursor theme.

## 0.4.2 — 2026-11-06

### Fixed

- Live shells survive a real logout. In 0.4.1 the daemon survived but closed every session: the thin clients are hung up when the session ends, a thin client turned SIGHUP into `close`, and the daemon closed a still-connected session the moment its client went away. SIGHUP now only hangs up the client (exit 129; SIGTERM and SIGINT still close the window). A session whose client hangs up while the daemon is still connected closes after 2 s, unless the Wayland connection is lost first, in which case it is detached and kept for reattach.

### Added

- `scripts/g3/g3.sh logout`: the restart leg done the way a real logout does it (thin clients hung up, clean compositor quit).

## 0.4.1 — 2026-11-06

### Fixed

- The daemon survives a real logout. It panicked ("RefCell already borrowed") instead of detaching when the compositor exited with a key-repeat timer armed (a key held at the time), so no live shell reattached after a CDE restart.
- Copy and paste work. The clipboard and primary-selection devices were never bound for the seat present at startup, so selection, `Ctrl+Shift+C`/`Ctrl+Shift+V`, middle-click paste and OSC 52 all did nothing, in every mode.

## 0.4.0 — 2026-11-05

### Added

- Loss recovery (plan 03, phase 3): the cterm daemon is detached from its Wayland connection, so when the compositor goes away its PTYs and sessions live on and it reconnects when a compositor comes back.
- Reattach by session key: CDE gives each terminal spawn a `CRUCIBLE_TERM_SESSION` key; a thin client that presents a key the daemon already holds reattaches that live session instead of starting a new shell. A newer client for the same key takes over and the older one gets `Superseded` and exits 0.
- Config key `detached-timeout` (seconds, default 30, `0` = never): how long a detached session waits after a reconnect for its client to reattach before it is closed.
- `scripts/g3/g3.sh`: the G3 fault-injection harness (daemon SIGKILL, daemon SIGSEGV, compositor kill and restart).

### Changed

- **Breaking:** the daemon wire protocol is now v2. A 0.4.0 client that finds a v1 (0.3.x) daemon falls back to standalone; restart the daemon after upgrading.

### G3

- Measured: pass, 2 of 2 runs per leg. After a daemon SIGKILL or SIGSEGV, no workspace entries are lost and lost placeholders show in their original slots. After a compositor restart, the live shells reattach. Harness note: Rust's runtime swallows the first SIGSEGV, so the harness sends a second one.

## 0.3.0 — 2026-11-05

### Added

- Daemon mode (plan 02, phase 2): `cterm daemon` owns every PTY and VT session on one Wayland connection with shared font caches; `cterm` becomes a thin client that hands argv/cwd/env to the daemon and exits with the shell's status. The daemon is spawned on demand (socket and lock under `$XDG_RUNTIME_DIR/cterm/`, log under `$XDG_STATE_HOME/crucible-term/daemon.log`) and lingers per `daemon-linger`.
- Config key `mode` (`standalone` | `auto`) and `--standalone`. **The default stays `standalone`**; `mode "auto"` uses the daemon and falls back to standalone when it is unavailable or refuses.
- Window identity: in daemon mode each window binds CDE's `crucible-window-identity-v1` grant (minted by CDE at spawn), so CDE places, captures and closes daemon windows by their own shell, not the daemon's pid. Without the global a granted open falls back to standalone.
- Hidden windows free their full-size shm buffers while CDE marks them `suspended` (standalone and daemon), and repaint in full on re-show.
- `scripts/g2/g2.sh`: the G2 measurement and end-to-end reversed-arrival harness.

### Changed

- Rendering paints straight into the shm buffer by buffer age (no persistent frame image); release builds use a fat-LTO profile. Standalone memory is now within 10% of foot.

### G2

- Measured (G2 result). Passes: reversed-arrival (unit and end to end), standalone window ≤ foot + 10% (+8.6%), hidden-window marginal ≤ 10 MiB (6.97 MiB), re-show content checksums. **Fails**: a visible daemon window is foot + 11.9% (limit + 5%), and warm-daemon first frame is 81.3 ms against G1's 64.2 ms (though below same-batch standalone's 149.9 ms). Per the plan, `mode` stays `standalone` and the user decides whether phase 3 proceeds.

## 0.2.0 — 2026-11-05

### Changed

- The executable is now `cterm` (the crate and project stay `crucible-term`; the config path, app id and stderr prefix are unchanged). `--help` and `--version` name `cterm`. The install step puts the binary at `~/.local/bin/cterm` and removes a binary left under the old name. A CDE config pointing at `crucible-term` must point at `cterm` instead.

### Added

- Launcher entry `share/cterm.desktop` (`Categories=System;TerminalEmulator;`), installed into `~/.local/share/applications`, so CDE's program launcher (`Super+Return`) lists `cterm` as a TERM row.

### G1

- The user accepted the measured part of G1 despite the memory miss (PSS +60% vs foot, limit +25%); the roadmap continues.

## 0.1.0 — 2026-11-05

### Added

- Per-window terminal on the rio-vt 0.5.29 VT core (plan 01, phase 1): one process per window with its own PTY, behind the `crucible-term-core` session seam (snapshot, cell-level delta, ED 1 correction).
- CPU renderer and Wayland window: fontconfig font discovery, glyph cache, fractional scale, background alpha.
- Input: xkbcommon keymaps and repeat, legacy and kitty keyboard encoding, mouse reporting (1000/1002/1003/1006) with Shift overriding it for local selection, bracketed paste and focus events.
- Selection (word, line, block) into the primary selection with middle-click paste; clipboard copy/paste on `Ctrl+Shift+C`/`Ctrl+Shift+V`; OSC 52 write while focused; scrollback viewport on `Shift+PageUp/PageDown`, `Shift+Home/End` and the wheel.
- KDL config at `$XDG_CONFIG_HOME/crucible-term/config.kdl` (font, colours and palette, alpha, scrollback, padding, cursor); a broken file falls back to defaults.
- CLI contract for CDE: `-e`, `--working-directory`, `-o key=value` with foot-compatible aliases (`pad=<x>x<y> center`, `font=<family>:size=<n>`, `colors-dark.*`), `--app-id`, `--title`; the shell's exit status is the process exit status; child exit detected through a pidfd.
- A deploy script and the G1 measurement harness `scripts/g1/`.

### Known gaps

- G1 measured part: PSS is 60% above foot (limit 25%); 50 MB throughput is at parity; the unicode corpus is 1.47x slower than foot. User acceptance is outstanding, and foot stays CDE's default terminal until G1 is decided.
- rio-vt records only OSC 133 A/P; OSC 7 with a non-local host is dropped; OSC 10/11 and OSC 52 reads are not answered; `CSI 0 q` resets to a steady block rather than the configured cursor; underline colour (SGR 58) is not drawn; some kitty keyboard flags are encoded as unset.
