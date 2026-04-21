//! Integration tests for the `evm` CLI binary.
//!
//! Each test invokes the compiled binary via `CARGO_BIN_EXE_evm` (set by Cargo
//! for integration tests) and asserts on its stdout.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn evm_bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_evm"))
}

fn stdout_of(mut cmd: Command) -> (bool, String, String) {
    let out = cmd.output().expect("failed to spawn evm binary");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn temp_path(name: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!(
        "evm-cli-test-{}-{}-{}",
        std::process::id(),
        name,
        // nanosecond suffix to avoid collisions across tests in the same process
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    p
}

#[test]
fn run_code_push_add() {
    // PUSH1 1, PUSH1 2, ADD -> stack [3], STOP at end-of-code.
    let (ok, stdout, _) = stdout_of({
        let mut c = evm_bin();
        c.args(["run", "--code", "0x6001600201"]);
        c
    });
    assert!(ok, "binary exited non-zero");
    assert!(stdout.contains("Stack:    [0x3]"), "stdout: {stdout}");
    assert!(stdout.contains("Return:   0x"), "stdout: {stdout}");
    assert!(stdout.contains("Status:   STOP"), "stdout: {stdout}");
}

#[test]
fn run_code_without_0x_prefix() {
    let (ok, stdout, _) = stdout_of({
        let mut c = evm_bin();
        c.args(["run", "--code", "6001600201"]);
        c
    });
    assert!(ok);
    assert!(stdout.contains("Stack:    [0x3]"), "stdout: {stdout}");
}

#[test]
fn run_return_opcode_sets_status_return() {
    // PUSH1 0x2a, PUSH1 0, MSTORE, PUSH1 32, PUSH1 0, RETURN
    // Writes 0x2a to mem[0..32] and returns it.
    let (ok, stdout, _) = stdout_of({
        let mut c = evm_bin();
        c.args(["run", "--code", "0x602a60005260206000f3"]);
        c
    });
    assert!(ok);
    assert!(stdout.contains("Status:   RETURN"), "stdout: {stdout}");
    // 32-byte big-endian 0x2a
    assert!(
        stdout.contains(
            "Return:   0x000000000000000000000000000000000000000000000000000000000000002a"
        ),
        "stdout: {stdout}"
    );
}

#[test]
fn run_file_with_hex_text() {
    let path = temp_path("hex.txt");
    fs::write(&path, "0x6001600201\n").unwrap();

    let (ok, stdout, _) = stdout_of({
        let mut c = evm_bin();
        c.args(["run", "--file"]).arg(&path);
        c
    });
    let _ = fs::remove_file(&path);
    assert!(ok);
    assert!(stdout.contains("Stack:    [0x3]"), "stdout: {stdout}");
    assert!(stdout.contains("Status:   STOP"), "stdout: {stdout}");
}

#[test]
fn run_file_with_raw_bytes() {
    let path = temp_path("raw.bin");
    fs::write(&path, &[0x60u8, 0x01, 0x60, 0x02, 0x01]).unwrap();

    let (ok, stdout, _) = stdout_of({
        let mut c = evm_bin();
        c.args(["run", "--file"]).arg(&path);
        c
    });
    let _ = fs::remove_file(&path);
    assert!(ok);
    assert!(stdout.contains("Stack:    [0x3]"), "stdout: {stdout}");
}

#[test]
fn trace_flag_emits_per_opcode_lines() {
    let (ok, stdout, _) = stdout_of({
        let mut c = evm_bin();
        c.args(["run", "--code", "0x6001600201", "--trace"]);
        c
    });
    assert!(ok);
    // Trace lines look like: "pc=0000 gas=... depth=0 stack=0  op=Push1"
    assert!(stdout.contains("pc="), "no trace output: {stdout}");
    assert!(stdout.contains("op="), "no trace output: {stdout}");
    // Final summary still printed after the trace.
    assert!(stdout.contains("Stack:    [0x3]"), "stdout: {stdout}");
}

#[test]
fn no_trace_without_flag() {
    let (ok, stdout, _) = stdout_of({
        let mut c = evm_bin();
        c.args(["run", "--code", "0x6001600201"]);
        c
    });
    assert!(ok);
    assert!(
        !stdout.contains("pc=") && !stdout.contains("op="),
        "unexpected trace output: {stdout}"
    );
}

#[test]
fn code_and_file_are_mutually_exclusive() {
    let path = temp_path("both.bin");
    fs::write(&path, "00").unwrap();

    let (ok, _stdout, stderr) = stdout_of({
        let mut c = evm_bin();
        c.args(["run", "--code", "0x00", "--file"]).arg(&path);
        c
    });
    let _ = fs::remove_file(&path);
    assert!(!ok, "expected non-zero exit when both --code and --file given");
    assert!(
        stderr.contains("cannot be used with") || stderr.contains("conflicts"),
        "stderr: {stderr}"
    );
}

#[test]
fn missing_code_and_file_errors() {
    let (ok, _stdout, stderr) = stdout_of({
        let mut c = evm_bin();
        c.args(["run"]);
        c
    });
    assert!(!ok);
    assert!(
        stderr.contains("--code") || stderr.contains("required"),
        "stderr: {stderr}"
    );
}

#[test]
fn low_gas_limit_reports_error_status() {
    // Same program but a gas limit too small to execute even one PUSH (cost 3).
    let (ok, stdout, _) = stdout_of({
        let mut c = evm_bin();
        c.args(["run", "--code", "0x6001600201", "--gas", "2"]);
        c
    });
    // The process itself still exits 0; the run just halts with an error.
    assert!(ok);
    assert!(stdout.contains("Stack:    []"), "stdout: {stdout}");
    // Gas used is reported as the full budget on error.
    assert!(stdout.contains("Gas used: 2"), "stdout: {stdout}");
}
