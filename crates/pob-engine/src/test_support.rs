//! For tests that need what isn't in the repository: a Path of Building checkout, or a file made
//! from one (the round-trip builds). Without it such a test is skipped, and says so, rather than
//! passing having checked nothing. Where the checkout is meant to be there (in CI, or with
//! `DORYANI_POB` set) a missing one fails the test instead (#639).

use std::io::Write;
use std::path::Path;

/// Whether what a test needs is missing for a reason that should fail it: CI, or a checkout named.
fn required() -> bool {
    std::env::var_os("CI").is_some() || std::env::var_os("DORYANI_POB").is_some()
}

/// The running test's name (cargo names each test's thread after it).
fn test_name() -> String {
    std::thread::current().name().unwrap_or("a test").to_owned()
}

/// Whether `ok` holds, `what` naming what it says is there. When it doesn't, the test is skipped
/// with a line saying why, or fails where it must be there.
pub fn present(ok: bool, what: &str) -> bool {
    if !ok {
        if required() {
            panic!("{what} is missing, and must be there in CI or with DORYANI_POB set");
        }
        // Straight to stderr: the test harness keeps back what a passing test prints with eprintln!.
        let _ = writeln!(std::io::stderr(), "SKIPPED {}: {what} is missing", test_name());
    }
    ok
}

/// Whether `upstream` is a Path of Building checkout (see [`present`]).
pub fn has_pob(upstream: &Path) -> bool {
    present(upstream.join("src/HeadlessWrapper.lua").exists(), &format!("the Path of Building checkout at {}", upstream.display()))
}

/// Reads a file a test needs, as `std::fs::read_to_string` does; a missing one is reported as
/// [`present`] reports it, and the error returned for the test to skip on.
pub fn fixture(path: impl AsRef<Path>) -> std::io::Result<String> {
    let path = path.as_ref();
    let read = std::fs::read_to_string(path);
    present(read.is_ok(), &path.display().to_string());
    read
}
