#![forbid(unsafe_code)]

use std::process::Command;

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_drm-core-smoke"))
        .args(args)
        .output()
        .expect("launch bootstrap binary")
}

#[test]
fn smoke_starts_and_stops_without_a_model() {
    let output = run(&["self-check"]);
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        [
            "core.state=ready model_required=false",
            "core.state=stopped"
        ]
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn no_arguments_runs_same_smoke() {
    let output = run(&[]);
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        [
            "core.state=ready model_required=false",
            "core.state=stopped"
        ]
    );
}

#[test]
fn help_does_not_start_runtime() {
    let output = run(&["--help"]);
    assert!(output.status.success());
    assert!(!String::from_utf8_lossy(&output.stdout).contains("core.state="));
}

#[test]
fn unknown_or_extra_arguments_fail_without_bootstrap() {
    for args in [&["unknown"][..], &["self-check", "extra"][..]] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
    }
}
