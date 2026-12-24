//! Records the source commit as `vgc_engine.__commit__`: `$VGC_SOURCE_COMMIT` when
//! set (a build from an archive, or CI's containers, where git can't answer), else
//! git's HEAD, with `-dirty` after it when a tracked file has changes, else
//! `unknown`.

use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn main() {
    println!("cargo:rerun-if-env-changed=VGC_SOURCE_COMMIT");
    // The crates, for `-dirty`, and git's record of HEAD.
    println!("cargo:rerun-if-changed=..");
    if let Some(log) = git(&["rev-parse", "--path-format=absolute", "--git-path", "logs/HEAD"]) {
        println!("cargo:rerun-if-changed={log}");
    }
    let given = std::env::var("VGC_SOURCE_COMMIT").ok().filter(|c| !c.is_empty());
    let commit = given.or_else(|| {
        let head = git(&["rev-parse", "HEAD"])?;
        let changed = git(&["status", "--porcelain", "--untracked-files=no"]).is_none_or(|s| !s.is_empty());
        Some(if changed { format!("{head}-dirty") } else { head })
    });
    println!("cargo:rustc-env=VGC_SOURCE_COMMIT={}", commit.as_deref().unwrap_or("unknown"));
}
