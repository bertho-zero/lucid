// The command line of the compiler. The compiler is the library, src/lib.rs, which the
// playground also builds for WebAssembly, without the command line (src/playground.rs).
fn main() -> std::process::ExitCode {
    lucidc::main()
}
