pub mod adapter;
pub mod artifact;
pub mod choice;
pub mod session;
pub mod sha256;

#[derive(Debug, PartialEq, Eq)]
pub struct Event<'a> {
    pub actor: &'a str,
    pub kind: &'a str,
    pub value: &'a str,
}

pub fn read_trace(input: &str) -> Result<Vec<Event<'_>>, String> {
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

pub fn first_difference(expected: &[Event<'_>], actual: &[Event<'_>]) -> Option<usize> {
    expected
        .iter()
        .zip(actual)
        .position(|(a, b)| a != b)
        .or_else(|| (expected.len() != actual.len()).then_some(expected.len().min(actual.len())))
}

/// A replay observation did not match the next recorded logical event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Divergence {
    pub index: usize,
}

/// A host-driven, fail-sticky cursor over an already captured transcript.
/// A matching observation is not permission to execute an actor: the VM
/// remains responsible for lifecycle, generation and dispatch eligibility.
pub struct ReplayCursor<'a, 'event> {
    expected: &'a [Event<'event>],
    next: usize,
    failure: Option<Divergence>,
}

impl<'a, 'event> ReplayCursor<'a, 'event> {
    pub fn new(expected: &'a [Event<'event>]) -> Self {
        Self {
            expected,
            next: 0,
            failure: None,
        }
    }

    pub fn position(&self) -> usize {
        self.next
    }

    pub fn peek(&self) -> Option<&Event<'event>> {
        if self.failure.is_some() {
            return None;
        }
        self.expected.get(self.next)
    }

    /// Accept exactly the next observation, or permanently latch divergence.
    pub fn observe(&mut self, actual: &Event<'_>) -> Result<(), Divergence> {
        if let Some(failure) = self.failure {
            return Err(failure);
        }
        if self.peek().is_some_and(|event| {
            event.actor == actual.actor && event.kind == actual.kind && event.value == actual.value
        }) {
            self.next += 1;
            return Ok(());
        }
        let failure = Divergence { index: self.next };
        self.failure = Some(failure);
        Err(failure)
    }

    /// Reject incomplete replay even if every observed prefix event matched.
    pub fn finish(self) -> Result<(), Divergence> {
        if let Some(failure) = self.failure {
            return Err(failure);
        }
        if self.next != self.expected.len() {
            return Err(Divergence { index: self.next });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_matches_complete_logical_sequence() {
        let expected = read_trace(
            "0\ta\tadmit\t7\n1\ta\tdispatch\t1\n2\ta\ttimer\t9\n3\ta\tcancel\t9",
        )
        .unwrap();
        let mut cursor = ReplayCursor::new(&expected);
        for (index, event) in expected.iter().enumerate() {
            assert_eq!(cursor.position(), index);
            assert_eq!(cursor.peek(), Some(event));
            assert_eq!(cursor.observe(event), Ok(()));
        }
        assert_eq!(cursor.peek(), None);
        assert_eq!(cursor.finish(), Ok(()));
    }

    #[test]
    fn divergence_is_sticky_and_cannot_be_retried_away() {
        let expected = read_trace("0\ta\tdispatch\t1\n1\tb\tdispatch\t2").unwrap();
        let mut cursor = ReplayCursor::new(&expected);
        assert_eq!(cursor.observe(&expected[1]), Err(Divergence { index: 0 }));
        assert_eq!(cursor.peek(), None);
        assert_eq!(cursor.observe(&expected[0]), Err(Divergence { index: 0 }));
        assert_eq!(cursor.position(), 0);
        assert_eq!(cursor.finish(), Err(Divergence { index: 0 }));
    }

    #[test]
    fn missing_and_extra_events_fail_at_exact_boundary() {
        let expected = read_trace("0\ta\tdispatch\t1").unwrap();
        assert_eq!(
            ReplayCursor::new(&expected).finish(),
            Err(Divergence { index: 0 })
        );
        let mut cursor = ReplayCursor::new(&expected);
        assert_eq!(cursor.observe(&expected[0]), Ok(()));
        assert_eq!(cursor.observe(&expected[0]), Err(Divergence { index: 1 }));
        assert_eq!(cursor.finish(), Err(Divergence { index: 1 }));
    }

    #[test]
    fn cursor_agrees_with_batch_comparison() {
        let traces = [
            "",
            "0\ta\tdispatch\t1",
            "0\tb\tdispatch\t1",
            "0\ta\tdispatch\t1\n1\ta\tcancel\t2",
            "0\ta\tdispatch\t1\n1\ta\tcancel\t3",
        ];
        for expected in traces {
            for observed in traces {
                let expected = read_trace(expected).unwrap();
                let observed = read_trace(observed).unwrap();
                let mut cursor = ReplayCursor::new(&expected);
                for event in &observed {
                    if cursor.observe(event).is_err() {
                        break;
                    }
                }
                assert_eq!(
                    cursor.finish().err().map(|error| error.index),
                    first_difference(&expected, &observed)
                );
            }
        }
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
                let mut cursor = ReplayCursor::new(&parsed[i]);
                for event in &parsed[j] {
                    if cursor.observe(event).is_err() {
                        break;
                    }
                }
                assert_eq!(cursor.finish().err().map(|error| error.index), witness);
                comparisons += 1;
            }
        }
        assert_eq!(comparisons, 116_281);
    }
}
