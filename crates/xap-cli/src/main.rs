use std::env;
use std::error::Error;
use std::fs;
use std::io::{self, BufWriter};
use std::path::Path;
use std::process;

use xapvm::asm;
use xapvm::backend::{Backend, XasmBackend, XvmBackend};
use xapvm::lang::Compiler;
use xapvm::vm::{bytecode, disasm, Vm};

fn print_usage() {
    eprintln!(
        "Usage:\n\
         \x20 xapvm run <file.xap|.xasm|.xvm>\n\
         \x20 xapvm build <file.xap> -o <out> [--target xvm|xasm]\n\
         \x20 xapvm asm <file.xasm> -o <out.xvm>\n\
         \x20 xapvm disasm <file.xvm|.xasm>\n\
         \x20 xapvm check <file.xap|.xasm>"
    );
}

fn validate_target(target: &str) -> Result<&str, Box<dyn Error>> {
    match target {
        "xvm" | "xasm" => Ok(target),
        other => Err(format!("unknown target `{other}` (expected xvm or xasm)").into()),
    }
}

fn run_cli() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        print_usage();
        return Err("missing subcommand".into());
    }

    match args[0].as_str() {
        "run" => {
            if args.len() != 2 {
                print_usage();
                return Err("`run` expects <file>".into());
            }
            let path = Path::new(&args[1]);
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
            let program = match ext {
                "xap" => {
                    let compiled = Compiler::new().compile_file(&args[1])?;
                    for w in &compiled.warnings {
                        eprintln!("warning: {w}");
                    }
                    if let Some(t) = compiled.config.target.as_deref() {
                        validate_target(t)?;
                    }
                    XvmBackend.generate(&compiled.module)?
                }
                "xasm" => {
                    let src = fs::read_to_string(path)?;
                    asm::assemble(&src)?
                }
                "xvm" => {
                    let bytes = fs::read(path)?;
                    bytecode::decode(&bytes)?
                }
                other => {
                    return Err(format!("unsupported file extension `.{other}`").into());
                }
            };
            let stdout = io::stdout();
            let mut out = BufWriter::new(stdout.lock());
            let mut vm = Vm::new(&program);
            vm.run(&mut out)?;
        }
        "build" => {
            if args.len() < 4 {
                print_usage();
                return Err("`build` expects <file.xap> -o <out> [--target xvm|xasm]".into());
            }
            let input = &args[1];
            let mut output: Option<&str> = None;
            let mut target_flag: Option<&str> = None;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "-o" => {
                        i += 1;
                        output = args.get(i).map(|s| s.as_str());
                    }
                    "--target" => {
                        i += 1;
                        target_flag = Some(
                            args.get(i)
                                .map(|s| s.as_str())
                                .ok_or("missing value for --target")?,
                        );
                    }
                    other => {
                        print_usage();
                        return Err(format!("unknown argument `{other}`").into());
                    }
                }
                i += 1;
            }
            let out_path = output.ok_or("missing `-o <out>`")?;
            let compiled = Compiler::new().compile_file(input)?;
            for w in &compiled.warnings {
                eprintln!("warning: {w}");
            }
            let target = target_flag
                .or(compiled.config.target.as_deref())
                .unwrap_or("xvm");
            match validate_target(target)? {
                "xvm" => {
                    let bytes = XvmBackend.to_bytes(&compiled.module)?;
                    fs::write(out_path, bytes)?;
                }
                "xasm" => {
                    let text = XasmBackend.generate(&compiled.module)?;
                    fs::write(out_path, text)?;
                }
                _ => unreachable!(),
            }
        }
        "asm" => {
            if args.len() != 4 || args[2] != "-o" {
                print_usage();
                return Err("`asm` expects <file.xasm> -o <out.xvm>".into());
            }
            let src = fs::read_to_string(&args[1])?;
            let program = asm::assemble(&src)?;
            let bytes = bytecode::encode(&program);
            fs::write(&args[3], bytes)?;
        }
        "disasm" => {
            if args.len() != 2 {
                print_usage();
                return Err("`disasm` expects <file.xvm|.xasm>".into());
            }
            let path = Path::new(&args[1]);
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
            let program = match ext {
                "xvm" => {
                    let bytes = fs::read(path)?;
                    bytecode::decode(&bytes)?
                }
                "xasm" => {
                    let src = fs::read_to_string(path)?;
                    asm::assemble(&src)?
                }
                other => {
                    return Err(format!("unsupported file extension `.{other}`").into());
                }
            };
            print!("{}", disasm::disassemble(&program));
        }
        "check" => {
            if args.len() != 2 {
                print_usage();
                return Err("`check` expects <file.xap|.xasm>".into());
            }
            let path = Path::new(&args[1]);
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
            match ext {
                "xap" => {
                    let compiled = Compiler::new().compile_file(&args[1])?;
                    for w in &compiled.warnings {
                        eprintln!("warning: {w}");
                    }
                    if let Some(t) = compiled.config.target.as_deref() {
                        validate_target(t)?;
                    }
                    XvmBackend.generate(&compiled.module)?;
                }
                "xasm" => {
                    let src = fs::read_to_string(path)?;
                    asm::assemble(&src)?;
                }
                other => {
                    return Err(format!(
                        "unsupported file extension `.{other}` (expected .xap or .xasm)"
                    )
                    .into());
                }
            }
        }
        other => {
            print_usage();
            return Err(format!("unknown subcommand `{other}`").into());
        }
    }

    Ok(())
}

fn main() {
    if let Err(err) = run_cli() {
        eprintln!("error: {err}");
        process::exit(1);
    }
}
