//! Scripts that a test writes and a child runs.

use std::path::Path;
use std::process::Command;

/// Writes `contents` to `path` as an executable file, replacing what is there, and makes its
/// directory first.
///
/// A child writes it, never the test's own process. Linux refuses to run a file that any process
/// holds open for writing ("Text file busy"), and a process that another test forks meanwhile
/// inherits every open file of this one until it starts its own program.
pub fn write_script(path: &Path, contents: &str) {
    std::fs::create_dir_all(path.parent().expect("parent")).expect("directories");
    let status = Command::new("sh")
        .args(["-c", r#"printf %s "$2" >"$1" && chmod 755 "$1""#, "sh"])
        .arg(path)
        .arg(contents)
        .status()
        .expect("sh");
    assert!(status.success(), "sh writes {}", path.display());
}
