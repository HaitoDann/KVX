//! kvx-runner: host-side tool for KVX.
//!
//! Holds all the non-trivial build/run logic so that the Makefile stays a
//! thin list of entry points. Subcommands:
//!
//! ```text
//! fetch-limine                  fetch + verify pinned Limine (build/limine)
//! limine-hashes                 print SHA-256 of the fetched files (lock upgrades)
//! iso   <kernel> <out.iso>      build a hybrid BIOS+UEFI ISO
//! run   [--uefi] <kernel>       boot interactively (serial on stdio)
//! debug [--uefi] <kernel>       boot paused with a gdb stub, attach gdb
//! test  [--uefi] <kernel>       boot a test kernel, enforce timeouts, map exit code
//! cargo-runner <kernel>         used by `cargo test`/`cargo run` (test binaries are tested)
//! selfcheck                     prove that a failing / hung kernel test is reported
//! ```
//!
//! Environment: `KVX_FIRMWARE=uefi` (same as `--uefi`), `KVX_TEST_TIMEOUT`
//! (seconds per test, default 10), `KVX_GLOBAL_TIMEOUT` (seconds, default
//! 120), `OVMF_CODE` / `OVMF_VARS` (firmware paths).

mod lock;
mod monitor;

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

type Result<T = ()> = std::result::Result<T, String>;

/// QEMU exit status for `isa-debug-exit` value 0x10 (see kernel `qemu.rs`).
const QEMU_SUCCESS: i32 = 33;
const QEMU_FAILURE: i32 = 35;

fn main() -> ExitCode {
    match real_main() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("kvx-runner: error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn real_main() -> Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut uefi = std::env::var("KVX_FIRMWARE").is_ok_and(|v| v == "uefi");
    let mut pos = Vec::new();
    for a in &args {
        match a.as_str() {
            "--uefi" => uefi = true,
            "--bios" => uefi = false,
            _ => pos.push(a.as_str()),
        }
    }
    let fw = if uefi { Firmware::Uefi } else { Firmware::Bios };
    match pos.as_slice() {
        ["fetch-limine"] => fetch_limine().map(drop),
        ["limine-hashes"] => limine_hashes(),
        ["iso", kernel, out] => build_iso(Path::new(kernel), Path::new(out)),
        ["run", kernel] => run(Path::new(kernel), fw, false),
        ["debug", kernel] => run(Path::new(kernel), fw, true),
        ["test", kernel] => test(Path::new(kernel), fw),
        ["selfcheck"] => selfcheck(),
        ["cargo-runner", kernel, ..] => {
            if is_test_binary(Path::new(kernel)) {
                test(Path::new(kernel), fw)
            } else {
                run(Path::new(kernel), fw, false)
            }
        }
        _ => Err(format!(
            "usage: see `{}` source header; got {args:?}",
            file!()
        )),
    }
}

/// Cargo names test executables `<name>-<16 hex digit hash>`, while the
/// kernel built by `cargo build`/`cargo run` is plain `kvx-kernel`.
fn is_test_binary(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    name.rsplit_once('-')
        .is_some_and(|(_, h)| h.len() == 16 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

// ---------------------------------------------------------------- paths

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root")
}

fn build_dir() -> PathBuf {
    root().join("build")
}

// ---------------------------------------------------------------- helpers

fn cmd(program: &str) -> Command {
    Command::new(program)
}

/// Run a command quietly; show its output only if it fails.
fn quiet(mut c: Command) -> Result {
    let o = c
        .output()
        .map_err(|e| format!("cannot run {:?}: {e}", c.get_program()))?;
    if o.status.success() {
        Ok(())
    } else {
        eprint!(
            "{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        );
        Err(format!("{:?} failed with {}", c.get_program(), o.status))
    }
}

fn status(mut c: Command) -> Result {
    let s = c
        .status()
        .map_err(|e| format!("cannot run {:?}: {e}", c.get_program()))?;
    if s.success() {
        Ok(())
    } else {
        Err(format!("{:?} failed with {s}", c.get_program()))
    }
}

fn env_secs(name: &str, default: u64) -> Result<Duration> {
    match std::env::var(name) {
        Ok(v) => v
            .parse()
            .map(Duration::from_secs)
            .map_err(|_| format!("{name}={v}: not a number")),
        Err(_) => Ok(Duration::from_secs(default)),
    }
}

// ---------------------------------------------------------------- Limine

fn read_lock() -> Result<lock::Lock> {
    let p = root().join("tools/limine.lock");
    let text = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    lock::parse(&text)
}

/// Clone exactly the pinned commit into `dir` (replacing it).
fn checkout(lock: &lock::Lock, dir: &Path) -> Result {
    if dir.exists() {
        std::fs::remove_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let git = |args: &[&str]| {
        let mut c = cmd("git");
        c.arg("-C")
            .arg(dir)
            .args(["-c", "advice.detachedHead=false"])
            .args(args);
        status(c)
    };
    git(&["init", "-q"])?;
    git(&["fetch", "-q", "--depth", "1", &lock.repo, &lock.commit])?;
    git(&["checkout", "-q", "FETCH_HEAD"])?;
    let out = cmd("git")
        .arg("-C")
        .arg(dir)
        .args(["rev-parse", "HEAD"])
        .output()
        .map_err(|e| e.to_string())?;
    let head = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if head != lock.commit {
        return Err(format!("fetched commit {head}, expected {}", lock.commit));
    }
    Ok(())
}

/// Ensure `build/limine` holds the pinned, verified Limine and its host
/// tool. Cached files are re-verified on every call: a cache (local or CI)
/// is never trusted blindly.
fn fetch_limine() -> Result<PathBuf> {
    let lock = read_lock()?;
    let dir = build_dir().join("limine");
    if !lock::verify_dir(&lock, &dir).is_empty() {
        eprintln!("kvx-runner: fetching Limine {} ({})", lock.tag, lock.commit);
        checkout(&lock, &dir)?;
        let problems = lock::verify_dir(&lock, &dir);
        if !problems.is_empty() {
            return Err(format!(
                "Limine verification FAILED, refusing to use it:\n  {}",
                problems.join("\n  ")
            ));
        }
    }
    // Host tool used for `bios-install`; built from the verified source.
    // Rebuilt every time: it takes a fraction of a second and guarantees the
    // binary matches the verified source, even if the cache was tampered with.
    let mut c = cmd(&std::env::var("CC").unwrap_or_else(|_| "cc".into()));
    c.current_dir(&dir)
        .args(["-O2", "-std=c99", "limine.c", "-o", "limine"]);
    status(c)?;
    Ok(dir)
}

fn limine_hashes() -> Result {
    let lock = read_lock()?;
    let dir = build_dir().join("limine-unverified");
    checkout(&lock, &dir)?;
    for (_, name) in &lock.files {
        let bytes = std::fs::read(dir.join(name)).map_err(|e| format!("{name}: {e}"))?;
        println!("sha256 {} {name}", lock::sha256_hex(&bytes));
    }
    Ok(())
}

// ---------------------------------------------------------------- ISO

const LIMINE_CONF: &str = "\
timeout: 0
serial: yes

/KVX
    protocol: limine
    path: boot():/boot/kvx-kernel
";

/// Build a hybrid ISO: El Torito BIOS boot + EFI system partition image,
/// plus Limine's BIOS stage installed into the image (so it also boots
/// when written to a disk).
fn build_iso(kernel: &Path, out: &Path) -> Result {
    let limine = fetch_limine()?;
    let staging = out.with_extension("iso.d");
    if staging.exists() {
        std::fs::remove_dir_all(&staging).map_err(|e| e.to_string())?;
    }
    let boot = staging.join("boot/limine");
    let efi = staging.join("EFI/BOOT");
    for d in [&boot, &efi] {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let copy = |from: &Path, to: &Path| {
        std::fs::copy(from, to)
            .map(drop)
            .map_err(|e| format!("copy {}: {e}", from.display()))
    };
    copy(kernel, &staging.join("boot/kvx-kernel"))?;
    for f in [
        "limine-bios.sys",
        "limine-bios-cd.bin",
        "limine-uefi-cd.bin",
    ] {
        copy(&limine.join(f), &boot.join(f))?;
    }
    copy(&limine.join("BOOTX64.EFI"), &efi.join("BOOTX64.EFI"))?;
    std::fs::write(boot.join("limine.conf"), LIMINE_CONF).map_err(|e| e.to_string())?;

    let mut x = cmd("xorriso");
    x.args(["-as", "mkisofs", "-quiet", "-R", "-r", "-J"])
        .args(["-b", "boot/limine/limine-bios-cd.bin"])
        .args([
            "-no-emul-boot",
            "-boot-load-size",
            "4",
            "-boot-info-table",
            "-hfsplus",
        ])
        .args([
            "-apm-block-size",
            "2048",
            "--efi-boot",
            "boot/limine/limine-uefi-cd.bin",
        ])
        .args([
            "-efi-boot-part",
            "--efi-boot-image",
            "--protective-msdos-label",
        ])
        .arg(&staging)
        .arg("-o")
        .arg(out);
    quiet(x)?;
    let mut b = cmd(limine.join("limine").to_str().unwrap());
    b.args(["bios-install", "--quiet"]).arg(out);
    quiet(b)
}

// ---------------------------------------------------------------- QEMU

#[derive(Clone, Copy, PartialEq)]
enum Firmware {
    Bios,
    Uefi,
}

fn qemu(iso: &Path, fw: Firmware, log: &Path) -> Result<Command> {
    let mut q = cmd("qemu-system-x86_64");
    q.args(["-M", "q35", "-m", "256M", "-no-reboot"])
        .args(["-device", "isa-debug-exit,iobase=0xf4,iosize=0x04"])
        // Log interrupts/exceptions and CPU resets: invaluable for triple faults.
        .args(["-d", "int,cpu_reset", "-D"])
        .arg(log)
        .arg("-cdrom")
        .arg(iso);
    if fw == Firmware::Uefi {
        let code =
            std::env::var("OVMF_CODE").unwrap_or_else(|_| "/usr/share/OVMF/OVMF_CODE_4M.fd".into());
        let vars_src =
            std::env::var("OVMF_VARS").unwrap_or_else(|_| "/usr/share/OVMF/OVMF_VARS_4M.fd".into());
        // OVMF writes to its variable store: give it a private copy.
        let vars = iso.with_extension("ovmf-vars.fd");
        std::fs::copy(&vars_src, &vars).map_err(|e| format!("{vars_src}: {e}"))?;
        q.arg("-drive")
            .arg(format!(
                "if=pflash,format=raw,unit=0,readonly=on,file={code}"
            ))
            .arg("-drive")
            .arg(format!(
                "if=pflash,format=raw,unit=1,file={}",
                vars.display()
            ));
    }
    Ok(q)
}

fn run(kernel: &Path, fw: Firmware, gdb: bool) -> Result {
    std::fs::create_dir_all(build_dir()).map_err(|e| e.to_string())?;
    let iso = build_dir().join("kvx.iso");
    build_iso(kernel, &iso)?;
    let mut q = qemu(&iso, fw, &root().join("qemu.log"))?;
    // Headless machine (CI, ssh): no window.
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        q.args(["-display", "none"]);
    }
    if !gdb {
        // mon:stdio multiplexes serial and the QEMU monitor: Ctrl-A X quits,
        // Ctrl-A C toggles the monitor.
        q.args(["-serial", "mon:stdio"]);
        eprintln!("kvx-runner: QEMU started (log: qemu.log). Quit: Ctrl-A X");
        return status(q);
    }
    // gdb owns the terminal, so the serial output goes to a file.
    let serial = build_dir().join("serial.log");
    q.arg("-serial")
        .arg(format!("file:{}", serial.display()))
        .args(["-s", "-S"]);
    let mut child = q.spawn().map_err(|e| format!("qemu: {e}"))?;
    eprintln!(
        "kvx-runner: QEMU paused, gdb stub on :1234, serial -> {}",
        serial.display()
    );
    let mut g = cmd("gdb");
    g.arg("-q")
        .arg(kernel)
        .args(["-ex", "target remote localhost:1234", "-ex", "break kmain"]);
    let r = status(g);
    kill(&mut child);
    r
}

fn kill(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn test(kernel: &Path, fw: Firmware) -> Result {
    use monitor::{Monitor, Verdict};
    let per_test = env_secs("KVX_TEST_TIMEOUT", 10)?;
    let global = env_secs("KVX_GLOBAL_TIMEOUT", 120)?;
    let iso = kernel.with_extension("iso");
    build_iso(kernel, &iso)?;
    let name = kernel.file_name().unwrap().to_string_lossy().to_string();
    let mut q = qemu(&iso, fw, &kernel.with_extension("qemu.log"))?;
    q.args(["-display", "none", "-serial", "stdio"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped());
    eprintln!(
        "kvx-runner: testing {name} ({} firmware)",
        if fw == Firmware::Uefi { "UEFI" } else { "BIOS" }
    );
    let mut child = q.spawn().map_err(|e| format!("qemu: {e}"))?;

    let (tx, rx) = mpsc::channel();
    let stdout = child.stdout.take().unwrap();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            match line {
                Ok(l) => {
                    if tx.send(l).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });

    let mut m = Monitor::new(Instant::now(), per_test, global);
    let mut eof = false;
    while *m.verdict() == Verdict::Running && !eof {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(line) => {
                println!("    {line}");
                m.line(&line, Instant::now());
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => eof = true,
        }
        m.tick(Instant::now());
    }

    let verdict = m.verdict().clone();
    // Give QEMU a moment to exit by itself after DONE/FAIL.
    let deadline = Instant::now() + Duration::from_secs(5);
    let code = loop {
        if let Ok(Some(s)) = child.try_wait() {
            break s.code();
        }
        if Instant::now() > deadline
            || matches!(
                verdict,
                Verdict::TestTimeout { .. } | Verdict::GlobalTimeout { .. }
            )
        {
            kill(&mut child);
            break None;
        }
        std::thread::sleep(Duration::from_millis(20));
    };

    let tally = format!(
        "{}/{} passed",
        m.passed,
        m.expected.map_or("?".into(), |n| n.to_string())
    );
    match verdict {
        Verdict::Passed if code == Some(QEMU_SUCCESS) => {
            eprintln!("kvx-runner: {name}: ok ({tally})");
            Ok(())
        }
        Verdict::Passed => Err(format!(
            "{name}: DONE printed but QEMU exited with {code:?} (expected {QEMU_SUCCESS})"
        )),
        Verdict::Failed { current, message } => Err(format!(
            "{name}: FAILED in {} ({tally}, QEMU status {code:?}, expected {QEMU_FAILURE}): {message}",
            current.as_deref().unwrap_or("<outside a test>")
        )),
        Verdict::TestTimeout { test } => Err(format!(
            "{name}: TIMEOUT: test `{test}` exceeded {}s ({tally})",
            per_test.as_secs()
        )),
        Verdict::GlobalTimeout { current } => Err(format!(
            "{name}: global TIMEOUT after {}s (running: {}, {tally})",
            global.as_secs(),
            current.as_deref().unwrap_or("<none>")
        )),
        Verdict::Running => Err(format!(
            "{name}: QEMU exited ({code:?}) without completing ({tally}); \
             triple fault? see {}",
            kernel.with_extension("qemu.log").display()
        )),
    }
}

/// Run deliberately broken kernel tests and check that the chain reports
/// them precisely. Guards against a runner bug turning failures into passes.
fn selfcheck() -> Result {
    let cases = [
        (
            "selfcheck-fail",
            "FAILED in kvx_kernel::tests::selfcheck_deliberate_failure",
        ),
        (
            "selfcheck-hang",
            "TIMEOUT: test `kvx_kernel::tests::selfcheck_deliberate_hang`",
        ),
    ];
    for (feature, expected) in cases {
        eprintln!("kvx-runner: selfcheck {feature}: expecting `{expected}`");
        let out = cmd("cargo")
            .current_dir(root().join("kernel"))
            .args(["test", "--lib", "--features", feature])
            .env("KVX_TEST_TIMEOUT", "3")
            .output()
            .map_err(|e| format!("cargo: {e}"))?;
        let stderr = String::from_utf8_lossy(&out.stderr);
        if out.status.success() {
            return Err(format!("selfcheck {feature}: tests PASSED but must fail"));
        }
        if !stderr.contains(expected) {
            return Err(format!(
                "selfcheck {feature}: `{expected}` not reported:\n{stderr}"
            ));
        }
        eprintln!("kvx-runner: selfcheck {feature}: ok");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_test_binaries() {
        assert!(is_test_binary(Path::new(
            "/t/deps/kvx_kernel-0892b5e915870e40"
        )));
        assert!(is_test_binary(Path::new(
            "/t/out/basic_boot-0123456789abcdef"
        )));
        assert!(!is_test_binary(Path::new("/t/debug/kvx-kernel")));
        assert!(!is_test_binary(Path::new("/t/debug/kvx-kernel-deadbeef")));
    }
}
