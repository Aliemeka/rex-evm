use std::fs;
use std::path::PathBuf;
use std::process;

use clap::{Parser, Subcommand};
use evm_core::evm::Evm;
use evm_lib::types::{BlockEnv, Transaction};
use primitive_types::U256;

#[derive(Parser)]
#[command(name = "evm", about = "A minimal EVM runner", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Execute EVM bytecode.
    Run {
        /// Bytecode as a hex string (with or without 0x prefix).
        #[arg(long, conflicts_with = "file", required_unless_present = "file")]
        code: Option<String>,

        /// Path to a file containing bytecode as hex text or raw bytes.
        #[arg(long, conflicts_with = "code")]
        file: Option<PathBuf>,

        /// Print a per-opcode execution trace.
        #[arg(long)]
        trace: bool,

        /// Gas limit for execution.
        #[arg(long, default_value_t = 1_000_000)]
        gas: u64,
    },
}

fn main() {
    let cli = Cli::parse();
    if let Err(e) = match cli.command {
        Command::Run {
            code,
            file,
            trace,
            gas,
        } => run(code, file, trace, gas),
    } {
        eprintln!("error: {e}");
        process::exit(1);
    }
}

fn run(
    code: Option<String>,
    file: Option<PathBuf>,
    trace: bool,
    gas: u64,
) -> Result<(), Box<dyn std::error::Error>> {
    let bytecode = load_bytecode(code, file)?;

    let tx = Transaction {
        from: Default::default(),
        to: Some(Default::default()),
        value: U256::zero(),
        data: bytecode,
        gas_limit: gas,
        gas_price: 0,
    };
    let mut evm = Evm::new(BlockEnv::default(), tx);
    evm.trace = trace;

    match evm.run() {
        Ok(result) => {
            let gas_used = gas.saturating_sub(result.gas_left);
            let stack: Vec<String> = result
                .final_stack
                .iter()
                .rev()
                .map(|v| format!("0x{:x}", v))
                .collect();
            println!("Stack:    [{}]", stack.join(", "));
            println!("Return:   0x{}", hex::encode(&result.return_data));
            println!("Gas used: {gas_used}");
            println!("Status:   {}", result.halt_reason.as_str());
        }
        Err(e) => {
            println!("Stack:    []");
            println!("Return:   0x");
            println!("Gas used: {gas}");
            println!("Status:   {e}");
        }
    }
    Ok(())
}

fn load_bytecode(
    code: Option<String>,
    file: Option<PathBuf>,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    match (code, file) {
        (Some(s), None) => Ok(decode_hex(&s)?),
        (None, Some(path)) => read_bytecode_file(&path),
        _ => unreachable!("clap enforces exactly one of --code / --file"),
    }
}

fn read_bytecode_file(path: &PathBuf) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let raw = fs::read(path)?;
    if let Ok(text) = std::str::from_utf8(&raw) {
        let cleaned: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        let stripped = cleaned
            .strip_prefix("0x")
            .or_else(|| cleaned.strip_prefix("0X"))
            .unwrap_or(&cleaned);
        if !stripped.is_empty() && stripped.chars().all(|c| c.is_ascii_hexdigit()) {
            return Ok(hex::decode(stripped)?);
        }
    }
    Ok(raw)
}

fn decode_hex(s: &str) -> Result<Vec<u8>, hex::FromHexError> {
    let trimmed = s.trim();
    let stripped = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed);
    let cleaned: String = stripped.chars().filter(|c| !c.is_whitespace()).collect();
    hex::decode(cleaned)
}
