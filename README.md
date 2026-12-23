# crucible-term

The terminal for Crucible Dev Env (CDE): a Rust Wayland terminal built on the rio-vt core, with a fast CPU renderer and light resource use.

The executable is `cterm` (the crate and project are `crucible-term`). The current release is 0.8.0. It runs either as a standalone per-window terminal or as a thin client of a per-user daemon (the systemd user service `cterm.service`) that owns every PTY, and its sessions survive a lost Wayland connection and reattach. `cterm attach` views a running session from any terminal, locally or over ssh, and `cterm new` starts a session with no window at all (see Attach). Release history is in [`CHANGELOG.md`](CHANGELOG.md).

## Usage

```
cterm [--standalone] [--working-directory DIR] [-o KEY=VALUE]... [--app-id ID] [--title T] [-e CMD [ARG]...]
cterm ls|attach|kill|new|has ...   (see Attach)
cterm daemon                       (the per-user daemon; normally started by cterm.socket, see Modes)
```

- `-e CMD [ARG]...` runs CMD; everything after `-e` is the child's argv, verbatim. Without it the window runs `$SHELL` (fallback `/bin/sh`).
- `--working-directory DIR` (or `--working-directory=DIR`) starts the child in DIR; a missing DIR warns and falls back to the current directory.
- `-o KEY=VALUE` / `--override KEY=VALUE` (repeatable) overrides a config key, applied after the config file. Unknown or invalid keys warn and are ignored.
- `--app-id ID` sets the xdg app id (default `crucible-term`); `--title T` sets the initial title (OSC 0/2 still updates it).
- `--help`, `--build`, `--version` answer without reading any config. An unknown flag prints usage on stderr and exits 2.
- The process exit status is the child's exit code (`128 + signal` when killed). The window closes when the child exits, even if a background process still holds the terminal.

## Config

`$XDG_CONFIG_HOME/crucible-term/config.kdl` (fallback `~/.config/crucible-term/config.kdl`), KDL. Every key is optional.

```kdl
font "JetBrains Mono" size=11.5      // default: monospace 11; size in (0, 200]
colors {
    foreground "#dcdccc"             // "#rrggbb" or "rrggbb" (quoted strings)
    background "#111111"
    cursor "#dcdccc"
    alpha 0.9                        // 0.0-1.0, clamped with a warning
    palette 1 "#f62b5a"              // index 0-15
}
scrollback lines=10000               // default 10000, at most 1000000 (clamped with a warning)
pad 6 6                              // logical px, default 2 2
center                               // optionally centre the grid in the spare pixels
cursor shape="block" blink=#false    // block | underline | beam; the child's DECSCUSR still overrides
include "~/.config/cde/terminal-theme/cterm.kdl"   // read another config file in place
```

`include "<path>"` (exactly one string) reads another config file at that point, so a theme can live in a generated or shared file. A leading `~` or `~/` is `$HOME`, an absolute path is used as is, and any other path is relative to the directory of the file that contains the `include`. Later keys win throughout: keys after the `include` override the included file's, and the included file's keys override earlier ones. Several `include` nodes are allowed and an included file may include others, up to depth 4 (deeper ones warn and are skipped, which also bounds cycles). A missing or unreadable included file warns once and is skipped; a malformed one warns and is ignored, like the main file. Included files are read whenever the config is read (each new window, and when the daemon starts); changing an included file is not watched, so it takes effect for the next window or daemon start, as for the main file.

A broken file never stops the terminal: each problem prints one `crucible-term: config: <file>:<line>: <msg>` line on stderr and that key keeps its default; a whole-file syntax error keeps all defaults. Unknown keys warn and are ignored.

### Recommended fonts

A character the configured font lacks is drawn from whatever other installed font has it, found through fontconfig; with none installed it shows as a missing-glyph box. Two extra fonts cover what terminal programs commonly print:

- Noto Color Emoji (Debian `fonts-noto-color-emoji`): colour emoji.
- Symbola (Debian `fonts-symbola`), or Noto Sans Symbols and Symbols 2 (`fonts-noto-core`, larger): symbols such as `⏵`, `⏸` and `⎿`, which DejaVu Sans Mono lacks and Claude Code uses.

The font list is read when the first window of a given font, size and scale opens, and later windows share it. After installing a font, close every such window or restart the daemon (which ends its shells); `cterm --standalone` shows the result at once.

### `-o` keys

| Key | Meaning |
| --- | --- |
| `font=<family>` / `font=<Family>:size=<n>` | family (foot syntax with size) |
| `font.size=<pt>` | font size |
| `colors.foreground`, `colors.background`, `colors.cursor` = `rrggbb` | colours |
| `colors.alpha=<0.0-1.0>` | background alpha |
| `colors.palette.<0-15>=rrggbb` | palette entry |
| `colors-dark.<key>=...` | foot alias for `colors.<key>` (CDE's overlay args use `colors-dark.background` and `colors-dark.alpha`) |
| `scrollback=<n>` (alias `scrollback.lines`) | scrollback rows |
| `pad=<x>x<y>` or `pad=<x>x<y> center` | padding (CDE's `pad={gap}x{gap} center`, as one argument) |
| `cursor.shape=block\|underline\|beam` (alias `cursor.style`), `cursor.blink=true\|false\|yes\|no` | cursor |
| `mode=standalone\|daemon\|auto` | how the window runs (see Modes) |
| `daemon-linger=<s>` | daemon idle-exit seconds (see Modes) |
| `daemon-start=<service\|spawn>` | how a client reaches the daemon (see Modes) |
| `attach-prefix=C-<char>` | prefix key of `cterm attach` (default `C-\`; see Attach) |
| `detached-timeout=<s>` | seconds a detached session waits for reattach after a reconnect or after its last viewer left; default 0 = never; a windowless session is exempt (see Modes, Attach) |
| `scrollback-persist=true\|false` | daemon: keep a durable record of each keyed session (default false; see Modes) |
| `persist-lines=<n>` | daemon: history rows per record (default 2000, clamped to `scrollback`) |
| `persist-days=<n>` | daemon: records older than n days are deleted at daemon start (default 14; 0 = never) |

## Modes

- Config key `mode` (file `mode "auto"` or `-o mode=…`): `standalone` (default, phase-1 behaviour: the window runs in this process), `daemon` (this `cterm` is a thin client of the per-user daemon, which owns the PTY and the window), or `auto` (the daemon only when the spawn carries `CRUCIBLE_WINDOW_GRANT`, else standalone). `--standalone` forces standalone whatever the config says.
- Under CDE, `auto` runs each spawned window through the daemon: CDE mints the grant and advertises the window-identity protocol. A granted `open` on a compositor without that protocol is answered `no-identity`, and the client falls back to standalone.
- One daemon serves the user, not one per display. Socket: `$XDG_RUNTIME_DIR/cterm/daemon.sock` in a `0700` directory (`WAYLAND_DISPLAY` plays no part, so an ssh login reaches the same socket); only the daemon's own UID is served. Lock: `daemon.lock` beside it, taken by a client that spawns the daemon.
- Start rule, config key `daemon-start`: `"service"` (default) only connects; the daemon is the systemd user unit `cterm.service`, socket-activated by `cterm.socket` (`cterm daemon` uses the listener systemd passes, else binds the path itself), and a missing or refusing socket makes the client run standalone with a one-line reason. `"spawn"` makes the client start `cterm daemon` itself (detached, under the lock) when nothing listens, for nested harnesses and hosts without the unit. Any other value warns and the default applies.
- Log: a service-started daemon logs to the journal (`journalctl --user -u cterm`); a client-spawned one appends to `$XDG_STATE_HOME/crucible-term/daemon.log` (fallback `~/.local/state/crucible-term/daemon.log`).
- Display: the daemon starts with no Wayland connection and never reads its own `WAYLAND_DISPLAY`. Each `open` names the client's display socket (absolute; a client with none runs standalone). With no live connection the daemon adopts that display and connects; while connected, an open from another display is refused `other-display` and that client runs standalone with a one-line reason, like `no-wayland`.
- The daemon stays resident after its last window. `daemon-linger N` (seconds, in the config the daemon reads when it starts; absent or 0 = off) makes it exit after N s with no windows and no clients.
- Wayland loss: the daemon *detaches* instead of exiting. Every session (PTY, child, VT state) stays live and keeps draining its PTY; a client EOF no longer closes a detached session; a child that exits while detached is still relayed. The daemon retries the display it adopted last every second. An `open` while detached adopts its own display and tries it once and is refused `no-wayland` if it is still gone (the client falls back to standalone). Standalone mode still exits on Wayland loss.
- Reattach by session key: CDE exports `CRUCIBLE_TERM_SESSION` (32 lowercase hex) to each granted spawn; the client sends it in `open` (a malformed value is ignored with one warning) and strips it from the child's environment on every path, like the grant. A *granted* open whose key names a *detached* session rebinds a new window to that live session (same root pid) instead of spawning; the previous client, if still connected, gets `superseded` and exits 0 silently. A key that names an attached session is never stolen (the new window spawns, unregistered, and the daemon logs it), and a key without a grant never reattaches.
- `detached-timeout N` (seconds, default 0 = never; daemon config): when the display comes back, each session still detached and without an attached viewer (a windowless session, see Attach, is exempt) gets N s to be reattached, else it is closed through the SIGHUP grace and logged. A reattach cancels its clock, and so does attaching a viewer; when the last viewer of a session that is still detached leaves (detach or hang-up) while the display is connected, the clock is armed again at N s. Another loss before expiry cancels every clock until the next reconnect.
- Durable scrollback (`scrollback-persist #true`, daemon config, default off; in the file the value must be the KDL boolean `#true`, a bare `true` is a syntax error): the daemon keeps one record per keyed session in `$XDG_STATE_HOME/crucible-term/sessions/<key>.vt` (directory `0700`, files `0600`, written atomically). A record is a versioned header plus the generic VT snapshot of the last `persist-lines` history rows and the screen: what was displayed, never raw PTY bytes or the environment. It is saved when output goes quiet (2 s) or after 30 s of unsaved output, never while the alternate screen is active (the last primary-screen record stands), and not when nothing changed. A granted open whose key names no live session but has a record replays it above the new child, below a faint `-- restored from record --` line (`restored session <id> from record (<n> rows)` in the log); reattach and no-steal keep priority, and replay output never reaches the PTY. A real close (child exit, window close, detached timeout, a client that died) writes the final state and deletes the record 6 s later; SIGTERM or SIGHUP to the daemon cancels pending deletions, saves every live session and exits 0, so a reboot keeps the records. Daemons on different runtime directories (nested harnesses) share the directory; a per-key `<key>.lock` (flock) keeps each record to one daemon. At start the daemon deletes records older than `persist-days` and stray temp files of dead daemons. The records can hold secrets that were printed on screen.
- Fallback: no `XDG_RUNTIME_DIR` or `WAYLAND_DISPLAY`, a daemon that cannot be reached or started within 2 s, a protocol-version mismatch (the wire is v3), or a `no-identity` or `no-wayland` refusal → the client runs the window standalone in-process with one warning.
- The client exits with its window's exit code. SIGTERM/SIGINT/SIGHUP to the client, or its death, closes the window (the child gets SIGHUP with a 500 ms grace). If the daemon dies the client exits 1 (`crucible-term: daemon connection lost`); `kill -9` of the daemon closes every window; so does SIGTERM or SIGHUP, which with `scrollback-persist` first saves the session records and exits 0.
- The child environment never contains `CRUCIBLE_WINDOW_GRANT`, in any mode.

## Attach

Five commands reach the sessions of the per-user daemon from any terminal, with no window and no Wayland connection. `SESSION` is a decimal id or a hex key prefix, as `cterm ls` prints them; each command answers `--help`.

- `cterm ls [HOST]` lists the sessions, one line each: id, short key, pid, `COLSxROWS`, window or detached, viewer count, title, working directory.
- `cterm attach [HOST:]SESSION` views the session in this terminal and types into it, alongside its window and any other viewer; the daemon renders for the viewer. Exit status: 0 on detach, the child's code when the session exits, 1 on a refusal or a lost daemon, 2 on a usage error or without a terminal.
- `cterm kill [HOST:]SESSION` closes a session as a window close does (SIGHUP, then the grace) and waits for its exit.
- Prefix key (config `attach-prefix "C-<char>"`, default `C-\`): the prefix then `d` detaches, the prefix twice sends one literal prefix, the prefix then any other key sends both.
- Size: the session follows the size of the latest active viewer. A viewer that attaches or types sizes it; a key press, paste or pointer press in the session's window takes the size back, and a window whose session another viewer sized shows the grid from its top-left corner, clipped or with a blank margin.
- `HOST` forms run `ssh [-t] -- HOST cterm …` and relay its exit status; `HOST` is `[A-Za-z0-9._@-]+` and may not start with `-`. The far side needs `cterm` on the PATH of a non-interactive ssh command (a login shell's PATH is not enough), and its daemon running (`cterm.socket` starts it).
- `cterm new [--key KEY] [--working-directory DIR] [-o KEY=VAL]... [--title T] [-e CMD [ARG]...]` starts a *windowless* session: it needs no display, never opens a window and never runs standalone, and prints its key (32 lowercase hex digits, random unless `--key` is given) and a newline. The session lists as `detached` in `cterm ls` (with `--title` until the child sets its own title), is addressed like any other (decimal id or hex key prefix), and `detached-timeout` never closes it. It never gets a window on any later display, even when a granted `open` names its key. Given the key of a live session, `new` starts nothing and exits 4, so `cterm new --key KEY` is "start unless live". The child lives in `cterm.service`'s cgroup, so a service restart ends it. Records follow `scrollback-persist` as for a keyed window (replayed when a restarted daemon starts a session with that key), but `attach` cannot show the replayed rows. A relative `--working-directory` is resolved against the caller's current directory; a missing one is refused. Exit status: 0 started, 1 refused (bad key, spawn failure), 2 usage, 3 daemon unreachable or older than 0.8.0 (restart `cterm.service`), 4 key already live. There is no `HOST:` form.
- `cterm has [HOST:]SESSION` exits 0 when the session is live, 1 when not (or ambiguous, with a message), 2 on a usage error, 3 when the daemon is unreachable or older than 0.8.0; it prints nothing and changes nothing. With `HOST` it runs `ssh -- HOST cterm has SESSION` and relays the status (255 when ssh cannot be started; the remote needs 0.8.0 or later).
- A daemon older than 0.7.0 does not know attach, and a plain deploy never restarts a running daemon: `attach` reports that the daemon must be restarted. Restarting `cterm.service` ends every shell in it, so pick a moment.
- The viewer is a terminal viewer only: no scrollback of its own yet (the terminal's own scrollback sees the picture as drawn), and a window close still closes the session.

## Using it from CDE

CDE spawns the terminal directly (no shell) as `[terminal, <terminal-args…>, <exec-flag>, <cmd…>]` and sets the working directory itself. In your CDE config:

```kdl
terminal "/path/to/cterm" exec-flag="-e"
```

with the existing `terminal-args "-o" "pad={gap}x{gap} center"` unchanged. To run the windows through the daemon, also set `mode "auto"` in the cterm config: CDE grants each window it spawns an identity and a session key, which `auto` needs (see Modes).

## Install

Build with `cargo build --release`, then install the binary as `~/.local/bin/cterm` (the path `cterm.service` runs) and the launcher entry `share/cterm.desktop` into `~/.local/share/applications` (CDE's `Super+Return` launcher lists it as a TERM row). For the daemon, install `share/systemd/cterm.socket` and `share/systemd/cterm.service` into `~/.local/share/systemd/user/`, then run `systemctl --user daemon-reload`, `systemctl --user enable --now cterm.socket` and `loginctl enable-linger`, so sessions outlive a logout. A running daemon keeps its old binary until `systemctl --user restart cterm.service`, which ends every shell in it. For `HOST:` forms, the far host needs the same install. A binary left under the old name `crucible-term` can be removed.
