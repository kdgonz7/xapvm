use std::fs;
use std::path::Path;
use std::process::Command;

use xapvm::asm;
use xapvm::backend::{Backend, XasmBackend, XvmBackend};
use xapvm::lang::Compiler;
use xapvm::vm::{bytecode, disasm, Vm};

fn run_program(prog: &xapvm::vm::Program) -> String {
    let mut out = Vec::new();
    let mut vm = Vm::new(prog);
    vm.run(&mut out).expect("VM execution failed");
    String::from_utf8(out).expect("non-UTF-8 output")
}

fn run_xasm_file(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("programs")
        .join("xasm")
        .join(name);
    let src = fs::read_to_string(path).unwrap();
    let prog = asm::assemble(&src).unwrap();
    let out = run_program(&prog);

    // Also verify disasm -> assemble roundtrip produces identical output
    let dis = disasm::disassemble(&prog);
    let reassembled = asm::assemble(&dis).unwrap();
    assert_eq!(run_program(&reassembled), out);

    // Also verify bytecode encode -> decode roundtrip produces identical output
    let encoded = bytecode::encode(&prog);
    let decoded = bytecode::decode(&encoded).unwrap();
    assert_eq!(run_program(&decoded), out);

    out
}

fn run_xap_file(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("programs")
        .join("xap")
        .join(name);
    let compiled = Compiler::new()
        .compile_file(path.to_str().unwrap())
        .unwrap();

    let xvm_prog = XvmBackend.generate(&compiled.module).unwrap();
    let xvm_out = run_program(&xvm_prog);

    let xasm_text = XasmBackend.generate(&compiled.module).unwrap();
    let xasm_prog = asm::assemble(&xasm_text).unwrap();
    let xasm_out = run_program(&xasm_prog);

    assert_eq!(
        xvm_out, xasm_out,
        "XvmBackend and XasmBackend outputs differed for {name}"
    );
    xvm_out
}

#[test]
fn xasm_programs() {
    assert_eq!(run_xasm_file("hello.xasm"), "Hello, world!\n");
    assert_eq!(
        run_xasm_file("countdown.xasm"),
        "5\n4\n3\n2\n1\nliftoff!\n"
    );
    assert_eq!(run_xasm_file("factorial.xasm"), "fact(10) = 3628800\n");
    assert_eq!(
        run_xasm_file("compare.xasm"),
        "eq: ok\n"
    );
}

#[test]
fn xap_programs() {
    assert_eq!(run_xap_file("hello.xap"), "Hello, world!\nIt's true!\n");
    assert_eq!(
        run_xap_file("fib.xap"),
        "0 1 1 2 3 5 8 13 21 34 55\n"
    );
    assert_eq!(
        run_xap_file("fizzbuzz.xap"),
        "1\n2\nFizz\n4\nBuzz\nFizz\n7\n8\nFizz\nBuzz\n11\nFizz\n13\n14\nFizzBuzz\n"
    );
    assert_eq!(
        run_xap_file("primes.xap"),
        "2 3 5 7 11 13 17 19 23 29 31 37 41 43 47\n"
    );
    assert_eq!(
        run_xap_file("macros.xap"),
        "limit = 5, double = 10\nmax = 9, min = 3\n-> add(2, 3)\nsum = 5\n"
    );
    assert_eq!(
        run_xap_file("globals_and_refs.xap"),
        "init: 10 20\nafter bump_global: 15\nlocal_v after add_one: 101\nlocal_v after add_two: 103\ncounter after add_one(counter): 16\nswapped: 2 1\n"
    );
    assert_eq!(
        run_xap_file("algo.xap"),
        "0\n1\n2\n3\n4\n5\n"
    );
    assert_eq!(
        run_xap_file("gc_demo.xap"),
        "arr: 10 40\ncollected: 1, live: 3\nnested: 777, byte: 90\nafter free collect: 1, live: 0\n"
    );
    assert_eq!(
        run_xap_file("threads_demo.xap"),
        "shared_sum = 50, buf[0] = 50\njoined = 50, live = 1\n"
    );

    let ini_out = run_xap_file("ini_demo.xap");
    let _ = fs::remove_file("xap_ini_in.ini");
    let _ = fs::remove_file("xap_ini_out.ini");
    assert_eq!(
        ini_out,
        "app = xapvm\n\n[server]\nhost = 127.0.0.1\nport = 9090\nworkers = 4\n\n[database]\nuser = admin\n\n[cache]\nttl = 60\ngc live after cleanup: 0\n"
    );
}

#[test]
fn cli_check_command_valid_and_invalid() {
    let bin = env!("CARGO_BIN_EXE_xapvm");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");

    let ok_xap = Command::new(bin)
        .args(["check", root.join("programs/xap/gc_demo.xap").to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        ok_xap.status.success(),
        "expected valid xap check to pass, stderr: {}",
        String::from_utf8_lossy(&ok_xap.stderr)
    );

    let ok_xasm = Command::new(bin)
        .args([
            "check",
            root.join("programs/xasm/factorial.xasm").to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        ok_xasm.status.success(),
        "expected valid xasm check to pass, stderr: {}",
        String::from_utf8_lossy(&ok_xasm.stderr)
    );

    let tmp_dir = std::env::temp_dir();
    let bad_xap_path = tmp_dir.join(format!("xap_cli_bad_{}.xap", std::process::id()));
    let bad_xasm_path = tmp_dir.join(format!("xap_cli_bad_{}.xasm", std::process::id()));

    fs::write(&bad_xap_path, "fn main() {\n    print(missing_var);\n}\n").unwrap();
    fs::write(&bad_xasm_path, ".code\nmain:\n    bogus_instr\n    halt\n").unwrap();

    let bad_xap = Command::new(bin)
        .args(["check", bad_xap_path.to_str().unwrap()])
        .output()
        .unwrap();
    let _ = fs::remove_file(&bad_xap_path);
    assert!(!bad_xap.status.success());
    let bad_xap_err = String::from_utf8_lossy(&bad_xap.stderr);
    assert!(
        bad_xap_err.contains("error:") && bad_xap_err.contains(":2:"),
        "unexpected xap error output: {bad_xap_err}"
    );

    let bad_xasm = Command::new(bin)
        .args(["check", bad_xasm_path.to_str().unwrap()])
        .output()
        .unwrap();
    let _ = fs::remove_file(&bad_xasm_path);
    assert!(!bad_xasm.status.success());
    let bad_xasm_err = String::from_utf8_lossy(&bad_xasm.stderr);
    assert!(
        bad_xasm_err.contains("error: line 3:"),
        "unexpected xasm error output: {bad_xasm_err}"
    );
}
