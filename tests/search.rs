use rustseek::Index;
use std::{fs, path::Path, process::Command};

const ROOT: &str = "examples/corpus";

#[test]
fn empty_and_unknown() {
    assert!(Index::default().search("rust", 5).is_empty());
    let (index, warnings) = Index::load(Path::new(ROOT)).unwrap();
    assert!(warnings.is_empty());
    for q in ["", "  ! ", "quasar"] {
        assert!(index.search(q, 5).is_empty());
    }
    assert!(index.search("rust", 0).is_empty());
}

#[test]
fn frequencies_or_and_limits() {
    let (index, _) = Index::load(Path::new(ROOT)).unwrap();
    let hits = index.search("RUST ownership ownership", 2);
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].contributions, [("ownership", 2), ("rust", 1)]);
    assert_eq!(hits[0].score, 3);
    assert_eq!(hits[0].length, 17);
    assert_eq!(hits[1].score, 2);
}

#[test]
fn accents_and_ties() {
    let (index, _) = Index::load(Path::new(ROOT)).unwrap();
    let hits = index.search("CAFE\u{301}", 5);
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].path, Path::new("fr/cafe.txt"));
    assert_eq!(hits[1].path, Path::new("fr/index.md"));
    assert!(
        hits.iter()
            .all(|h| h.score == 1 && h.snippet.contains("café"))
    );
}

#[test]
fn cli() {
    let run = |limit| {
        Command::new(env!("CARGO_BIN_EXE_rustseek"))
            .args([
                "search",
                ROOT,
                "rust ownership",
                "--explain",
                "--limit",
                limit,
            ])
            .output()
            .unwrap()
    };
    let output = run("1");
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("borrowing.txt (score 3)"));
    assert!(stdout.contains("ownership × 2 + rust × 1"));
    assert!(!stdout.contains("search.md"));
    assert!(!run("-1").status.success());
}

#[test]
fn bounded_traversal() {
    let base = std::env::temp_dir().join(format!("fixture-{}", std::process::id()));
    fs::create_dir(&base).unwrap();
    let root = base.join("docs");
    fs::create_dir(&root).unwrap();
    fs::write(base.join("outside.txt"), "needle").unwrap();
    fs::write(root.join("ignored.csv"), "needle").unwrap();
    fs::write(root.join("bad.txt"), [255]).unwrap();
    fs::write(root.join("empty.txt"), "").unwrap();
    fs::write(
        root.join("valid.MD"),
        format!("{}needle!", "padding ".repeat(50)),
    )
    .unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("../outside.txt", root.join("link.txt")).unwrap();
    #[cfg(windows)]
    let _ = std::os::windows::fs::symlink_file("../outside.txt", root.join("link.txt"));
    let (index, warnings) = Index::load(&root).unwrap();
    fs::remove_dir_all(&base).unwrap();
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].path.ends_with("bad.txt"));
    let hits = index.search("needle", 5);
    assert_eq!(hits.len(), 1);
    assert!(hits[0].snippet.starts_with("… "));
    assert!(hits[0].snippet.contains("needle!"));
}
#[cfg(windows)]
#[test]
fn locked_file_is_a_warning() {
    use std::os::windows::fs::OpenOptionsExt;
    let root = std::env::temp_dir().join(format!("locked-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .open(root.join("busy.txt"))
        .unwrap();
    fs::write(root.join("available.txt"), "available").unwrap();
    let (index, warnings) = Index::load(&root).unwrap();
    drop(file);
    fs::remove_dir_all(root).unwrap();
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].path.ends_with("busy.txt"));
    assert_eq!(index.search("available", 1).len(), 1);
}
