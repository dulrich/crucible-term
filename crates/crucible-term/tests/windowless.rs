//! `cterm new` / `cterm has` end to end: the real binary against a real `cterm daemon` on the
//! production `Host` path (no `CTERM_DEBUG_DAEMON_HEADLESS`, no `WAYLAND_DISPLAY`: nothing here
//! can open a window) on a private runtime dir, plus fake listeners for the old-daemon case.
#![allow(missing_docs)]

use std::ffi::OsString;
use std::io::{Read, Write};
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_cterm");

struct Env {
    root: PathBuf,
    daemon: Option<Child>,
}

impl Env {
    fn new(name: &str, daemon: bool) -> Env {
        let root = std::env::temp_dir().join(format!("ctw-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in ["run", "state", "cfg/crucible-term", "home", "bin", "work"] {
            std::fs::create_dir_all(root.join(d)).expect("mkdir");
        }
        let mut e = Env { root, daemon: None };
        if daemon {
            let log = std::fs::File::create(e.root.join("daemon.log")).unwrap();
            let child = Command::new(BIN)
                .arg("daemon")
                .env_clear()
                .envs(e.vars())
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(log)
                .spawn()
                .expect("daemon");
            e.daemon = Some(child);
            assert!(
                until(Duration::from_secs(5), || {
                    std::os::unix::net::UnixStream::connect(e.socket()).is_ok()
                }),
                "daemon listening"
            );
        }
        e
    }

    fn vars(&self) -> Vec<(OsString, OsString)> {
        let path = format!(
            "{}:{}",
            self.root.join("bin").display(),
            std::env::var("PATH").unwrap_or_default()
        );
        vec![
            ("PATH".into(), path.into()),
            ("HOME".into(), self.root.join("home").into()),
            ("XDG_RUNTIME_DIR".into(), self.root.join("run").into()),
            ("XDG_STATE_HOME".into(), self.root.join("state").into()),
            ("XDG_CONFIG_HOME".into(), self.root.join("cfg").into()),
        ]
    }

    fn socket(&self) -> PathBuf {
        self.root.join("run/cterm/daemon.sock")
    }

    /// `cterm ARGS` from `dir` with `vars` as the whole environment.
    fn run_in(&self, dir: &Path, vars: Vec<(OsString, OsString)>, args: &[&str]) -> Output {
        Command::new(BIN)
            .args(args)
            .current_dir(dir)
            .env_clear()
            .envs(vars)
            .stdin(Stdio::null())
            .output()
            .expect("cterm")
    }

    fn cterm(&self, args: &[&str]) -> Output {
        self.run_in(&self.root.clone(), self.vars(), args)
    }

    fn code(&self, args: &[&str]) -> i32 {
        self.cterm(args).status.code().expect("exited")
    }

    /// A fake daemon socket: answers the hello, then closes on the next frame.
    fn fake_old_daemon(&self) -> std::thread::JoinHandle<()> {
        let dir = self.root.join("run/cterm");
        std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let l = UnixListener::bind(dir.join("daemon.sock")).unwrap();
        let build = String::from_utf8(Command::new(BIN).arg("--build").output().unwrap().stdout)
            .unwrap()
            .trim()
            .to_string();
        std::thread::spawn(move || {
            while let Ok((mut s, _)) = l.accept() {
                let mut len = [0u8; 4];
                if s.read_exact(&mut len).is_err() {
                    continue;
                }
                let mut f = vec![0u8; u32::from_le_bytes(len) as usize];
                let _ = s.read_exact(&mut f);
                let mut h = vec![1u8];
                h.extend_from_slice(&3u32.to_le_bytes());
                h.extend_from_slice(&(build.len() as u32).to_le_bytes());
                h.extend_from_slice(build.as_bytes());
                let mut out = (h.len() as u32).to_le_bytes().to_vec();
                out.extend_from_slice(&h);
                let _ = s.write_all(&out);
                // The next frame (tag 17 or 18) is unknown to this daemon: drop the connection.
                if s.read_exact(&mut len).is_ok() {
                    let mut f = vec![0u8; u32::from_le_bytes(len) as usize];
                    let _ = s.read_exact(&mut f);
                }
            }
        })
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        if let Some(mut d) = self.daemon.take() {
            let _ = d.kill();
            let _ = d.wait();
        }
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn until(within: Duration, mut f: impl FnMut() -> bool) -> bool {
    let t = Instant::now();
    while t.elapsed() < within {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    f()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

#[test]
fn new_and_has_against_a_real_daemon() {
    let e = Env::new("e2e", true);
    let flag = e.root.join("go");
    let script = format!("while [ ! -e {} ]; do sleep 0.05; done", flag.display());
    let o = e.cterm(&["new", "--title", "resident", "-e", "sh", "-c", &script]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let out = text(&o.stdout);
    let key = out.strip_suffix('\n').expect("key and newline");
    assert!(
        key.len() == 32 && key.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
        "{key:?}"
    );
    assert!(o.stderr.is_empty(), "{}", text(&o.stderr));

    let o = e.cterm(&["new", "--key", key, "-e", "true"]);
    assert_eq!(o.status.code(), Some(4), "{}", text(&o.stderr));
    assert!(o.stdout.is_empty());
    assert!(text(&o.stderr).contains("already live"));

    assert_eq!(e.code(&["has", key]), 0);
    assert_eq!(e.code(&["has", &key[..8]]), 0);
    assert_eq!(e.code(&["has", "ffffffff"]), 1);

    let ls = text(&e.cterm(&["ls"]).stdout);
    let line = ls.lines().find(|l| l.contains(&key[..8])).expect(&ls);
    assert!(
        line.contains("detached") && line.contains("resident"),
        "{ls}"
    );

    // A malformed key is refused by the client: exit 1, nothing on stdout.
    for bad in ["nope", &key.to_uppercase(), &key[..31]] {
        let o = e.cterm(&["new", "--key", bad]);
        assert_eq!(o.status.code(), Some(1), "{bad}");
        assert!(o.stdout.is_empty() && text(&o.stderr).contains("bad-key"));
    }

    std::fs::write(&flag, "").unwrap();
    assert!(until(Duration::from_secs(5), || e.code(&["has", key]) == 1));
}

#[test]
fn relative_working_directory_is_the_callers() {
    let e = Env::new("cwd", true);
    let out = e.root.join("pwd.txt");
    std::fs::create_dir_all(e.root.join("work/sub")).unwrap();
    let script = format!("pwd > {}", out.display());
    let o = e.run_in(
        &e.root.join("work"),
        e.vars(),
        &[
            "new",
            "--working-directory",
            "sub",
            "-e",
            "sh",
            "-c",
            &script,
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert!(until(Duration::from_secs(5), || out.exists()
        && std::fs::metadata(&out)
            .map(|m| m.len() > 0)
            .unwrap_or(false)));
    let got = std::fs::read_to_string(&out).unwrap();
    let want = std::fs::canonicalize(e.root.join("work/sub")).unwrap();
    assert_eq!(Path::new(got.trim()), want);

    // A missing or non-directory working directory is refused by the client, never replaced.
    std::fs::write(e.root.join("work/file"), "").unwrap();
    for bad in ["missing", "file"] {
        let o = e.run_in(
            &e.root.join("work"),
            e.vars(),
            &["new", "--working-directory", bad],
        );
        assert_eq!(o.status.code(), Some(1), "{bad}");
        assert!(o.stdout.is_empty() && text(&o.stderr).contains("not a directory"));
    }
}

#[test]
fn old_daemon_and_no_daemon_exit_3() {
    let e = Env::new("old", false);
    // No socket at all.
    assert_eq!(e.code(&["new"]), 3);
    assert_eq!(e.code(&["has", "ab12"]), 3);
    let _l = e.fake_old_daemon();
    let o = e.cterm(&["new"]);
    assert_eq!(o.status.code(), Some(3));
    assert!(o.stdout.is_empty());
    let err = text(&o.stderr);
    assert!(
        err.contains("predates 0.8.0") && err.contains("restart cterm.service"),
        "{err}"
    );
    let o = e.cterm(&["has", "ab12"]);
    assert_eq!(o.status.code(), Some(3));
    assert!(text(&o.stderr).contains("restart cterm.service"));
}

#[test]
fn usage_errors_exit_2() {
    let e = Env::new("usage", false);
    for args in [
        &["new", "-e"][..],
        &["new", "--key"],
        &["new", "--bogus"],
        &["new", "h:x"],
        &["has"],
        &["has", "a", "b"],
        &["has", "zz"],
    ] {
        let o = e.cterm(args);
        assert_eq!(o.status.code(), Some(2), "{args:?}");
        assert!(o.stdout.is_empty());
    }
    for sub in ["new", "has"] {
        let o = e.cterm(&[sub, "--help"]);
        assert_eq!(o.status.code(), Some(0));
        assert!(text(&o.stdout).starts_with(&format!("usage: cterm {sub}")));
    }
}

#[test]
fn has_host_relays_ssh_and_reports_a_missing_ssh() {
    let e = Env::new("ssh", false);
    let ssh = e.root.join("bin/ssh");
    std::fs::write(
        &ssh,
        format!(
            "#!/bin/sh\necho \"$@\" > {}\nexit 7\n",
            e.root.join("args").display()
        ),
    )
    .unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&ssh, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    assert_eq!(e.code(&["has", "h-1:ab12"]), 7);
    assert_eq!(
        std::fs::read_to_string(e.root.join("args")).unwrap().trim(),
        "-- h-1 cterm has ab12"
    );
    // A PATH with no ssh: the failure to start it is 255, not "not live".
    let empty = e.root.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let o = e.run_in(
        &e.root,
        vec![("PATH".into(), empty.into())],
        &["has", "h-1:ab12"],
    );
    assert_eq!(o.status.code(), Some(255), "{}", text(&o.stderr));
    assert!(text(&o.stderr).contains("cannot start ssh"));
}
