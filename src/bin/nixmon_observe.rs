//! `nixmon-observe`: what a run is given as its observer. See `nixmon::ask`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let done = nixmon::ask::asked(std::env::args_os().skip(1))
        .and_then(|asked| nixmon::ask::run(&asked, std::io::stdin()));
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("nixmon-observe: {why}");
            ExitCode::FAILURE
        }
    }
}
