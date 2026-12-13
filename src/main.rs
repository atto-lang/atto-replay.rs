mod input;
use std::{env, process::ExitCode};

use atto_replay::{first_difference, read_trace};

fn run() -> Result<bool, String> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [expected_path, actual_path] = args.as_slice() else {
        return Err("usage: atto-replay EXPECTED ACTUAL".into());
    };
    let read = |path: &std::ffi::OsString| {
        input::text(
            input::open_file(path).map_err(|e| e.to_string())?,
            1024 * 1024,
        )
        .map_err(|e| format!("{}: {e}", path.to_string_lossy()))
    };
    let expected_source = read(expected_path)?;
    let actual_source = read(actual_path)?;
    let expected = read_trace(&expected_source).map_err(|e| format!("expected trace: {e}"))?;
    let actual = read_trace(&actual_source).map_err(|e| format!("actual trace: {e}"))?;
    if let Some(index) = first_difference(&expected, &actual) {
        println!(
            "event {index}: expected {:?}, observed {:?}",
            expected.get(index),
            actual.get(index)
        );
        return Ok(false);
    }
    println!("matched {} events", expected.len());
    Ok(true)
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_first_changed_or_missing_event() {
        let trace = read_trace("0\ta\tsend\t7\n1\tb\treceive\t7").unwrap();
        let changed = read_trace("0\ta\tsend\t7\n1\tb\treceive\t8").unwrap();
        assert_eq!(first_difference(&trace, &trace), None);
        assert_eq!(first_difference(&trace, &changed), Some(1));
        assert_eq!(first_difference(&trace, &trace[..1]), Some(1));
    }

    #[test]
    fn rejects_sequence_gaps() {
        assert!(read_trace("1\tb\treceive\t7").is_err());
        assert!(read_trace("0\tb\treceive\t7\textra").is_err());
        assert_eq!(read_trace("0\tb\treceive\t7 ").unwrap()[0].value, "7 ");
    }
}
