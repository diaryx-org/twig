//! `twig get` and `twig edit … -` through a pipe: what one prints, the other
//! puts back.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

fn scratch(name: &str, text: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("pipe-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join(name);
    fs::write(&file, text).unwrap();
    file
}

fn twig(args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_twig"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A command that refuses its arguments may exit before reading.
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    child.wait_with_output().unwrap()
}

fn stdout(args: &[&str]) -> String {
    let out = twig(args, "");
    assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

const PAGE: &str = "---\ntitle: A # keep\n---\n\n# One\n\n```rs\nfn a() {}\n\n```\n";

#[test]
fn get_prints_a_node_or_its_interior() {
    let page = scratch("get.md", PAGE);
    let page = page.to_str().unwrap();
    assert_eq!(stdout(&["get", page, "heading"]), "# One\n");
    assert_eq!(stdout(&["get", "--content", page, "heading"]), "One\n");
    assert_eq!(stdout(&["get", "--content", page, "metadata"]), "title: A # keep\n");
    for (path, want) in [("table", "no node matches"), ("9", "no node at path")] {
        let out = twig(&["get", page, path], "");
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        assert!(String::from_utf8_lossy(&out.stderr).contains(want));
    }
}

#[test]
fn what_get_prints_edit_puts_back() {
    let page = scratch("back.md", PAGE);
    let page = page.to_str().unwrap();
    // The code block's interior ends in a blank line, which must survive.
    for node in ["metadata", "heading", "code_block"] {
        let whole = stdout(&["get", page, node]);
        assert!(twig(&["edit", page, "--replace", node, "-"], &whole).status.success());
        assert_eq!(fs::read_to_string(page).unwrap(), PAGE, "{node}");
        let inside = stdout(&["get", "--content", page, node]);
        assert!(twig(&["edit", page, "--replace-content", node, "-"], &inside).status.success());
        assert_eq!(fs::read_to_string(page).unwrap(), PAGE, "{node}'s interior");
    }
}

#[test]
fn text_is_read_from_stdin() {
    let page = scratch("text.md", PAGE);
    let page = page.to_str().unwrap();
    assert!(twig(&["edit", page, "--replace-content", "metadata", "-"], "title: B\nn: 1\n").status.success());
    assert_eq!(fs::read_to_string(page).unwrap(), PAGE.replace("title: A # keep", "title: B\nn: 1"));
    let both = twig(&["edit", "-i", "md", "-", "--replace", "0", "-"], PAGE);
    assert_eq!(both.status.code(), Some(2));
    assert!(both.stdout.is_empty());
}
