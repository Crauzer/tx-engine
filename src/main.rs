use std::{env, error::Error as _, fs::File, io, process::ExitCode};

fn main() -> ExitCode {
    let Some(path) = env::args_os().nth(1) else {
        eprintln!("error: missing input file");
        return ExitCode::FAILURE;
    };

    let input = match File::open(&path) {
        Ok(file) => file,
        Err(err) => {
            eprintln!("error: cannot open {}: {err}", path.display());
            return ExitCode::FAILURE;
        }
    };

    let result = tx_engine::run(input, io::stdout().lock(), |rejection| {
        eprintln!("warning: {rejection}");
    });

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprint!("error: {err}");

            let mut source = err.source();
            while let Some(cause) = source {
                eprint!(": {cause}");
                source = cause.source();
            }

            eprintln!();
            ExitCode::FAILURE
        }
    }
}
