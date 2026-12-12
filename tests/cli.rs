use std::process::Command;

#[test]
fn git_and_process_contract() {
    assert!(
        Command::new("python3")
            .args(["tests/scenarios.py", "-v"])
            .env("TREE_BIN", env!("CARGO_BIN_EXE_freehand-tree"))
            .status()
            .expect("tests need python3")
            .success()
    );
}

#[test]
fn jj_contract() {
    assert!(
        Command::new("python3")
            .args(["tests/jujutsu.py", "-v"])
            .env("TREE_BIN", env!("CARGO_BIN_EXE_freehand-tree"))
            .status()
            .expect("tests need python3")
            .success()
    );
}
