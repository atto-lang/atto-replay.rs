mod input;
use std::{env, process::ExitCode};

#[derive(Debug, PartialEq, Eq)]
struct Event<'a> {
    actor: &'a str,
    kind: &'a str,
    value: &'a str,
}

fn read_trace(input: &str) -> Result<Vec<Event<'_>>, String> {
    let mut events = Vec::new();
    for (line, text) in input.lines().enumerate() {
        if text.trim().is_empty() || text.trim_start().starts_with('#') {
            continue;
        }
        let mut fields = text.split('\t');
        let (Some(seq), Some(actor), Some(kind), Some(value)) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            return Err(format!(
                "line {}: expected four tab-separated fields",
                line + 1
            ));
        };
        if fields.next().is_some() {
            return Err(format!(
                "line {}: expected exactly four tab-separated fields",
                line + 1
            ));
        }
        if seq.parse::<usize>().ok() != Some(events.len())
            || actor.is_empty()
            || kind.is_empty()
            || value.is_empty()
        {
            return Err(format!(
                "line {}: expected consecutive sequence {} and nonempty actor, kind and value",
                line + 1,
                events.len()
            ));
        }
        events.push(Event { actor, kind, value });
    }
    Ok(events)
}

fn first_difference(expected: &[Event<'_>], actual: &[Event<'_>]) -> Option<usize> {
    expected
        .iter()
        .zip(actual)
        .position(|(a, b)| a != b)
        .or_else(|| (expected.len() != actual.len()).then_some(expected.len().min(actual.len())))
}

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

#[cfg(test)]
mod bounded_difference_tests {
    use super::*;

    #[test]
    fn all_short_traces_report_first_differing_event() {
        let mut inputs = Vec::new();
        for length in 0..=4 {
            for mut code in 0..4_usize.pow(length) {
                let mut ids = Vec::new();
                let mut trace = String::new();
                for sequence in 0..length {
                    let id = code % 4;
                    code /= 4;
                    let (actor, kind, value) = [
                        ("a", "send", "1"),
                        ("b", "send", "1"),
                        ("a", "receive", "1"),
                        ("a", "send", "2"),
                    ][id];
                    ids.push(id);
                    trace.push_str(&format!("{sequence}\t{actor}\t{kind}\t{value}\n"));
                }
                inputs.push((ids, trace));
            }
        }
        assert_eq!(inputs.len(), 341);
        let parsed: Vec<_> = inputs
            .iter()
            .map(|(_, trace)| read_trace(trace).unwrap())
            .collect();
        let mut comparisons = 0;
        for (i, (expected, _)) in inputs.iter().enumerate() {
            for (j, (actual, _)) in inputs.iter().enumerate() {
                let witness = (0..expected.len().max(actual.len()))
                    .find(|&k| expected.get(k) != actual.get(k));
                assert_eq!(first_difference(&parsed[i], &parsed[j]), witness);
                comparisons += 1;
            }
        }
        assert_eq!(comparisons, 116_281);
    }
}
