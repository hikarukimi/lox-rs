mod lexer;
mod expr;
mod parser;
mod interpreter;
mod cases;
mod runner;

fn main() {
    let config = runner::RunConfig::from_args(std::env::args().skip(1));
    let summary = runner::run_all(&config);

    summary.report();
    if summary.failed > 0 {
        std::process::exit(1);
    }
}
