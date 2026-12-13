//! Logical replay choices, separate from observed events.
//! The runtime owns eligibility and dispatch; this module never dispatches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChoiceId {
    pub actor: u64,
    pub generation: u64,
    pub operation: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub struct RecordedChoice<'a> {
    pub time: u64,
    pub enabled: &'a [ChoiceId],
    pub selected: ChoiceId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChoiceFailure {
    Missing,
    InvalidEnabledSet,
    TimeRegression,
    DivergentTime,
    DivergentEnabledSet,
    IllegalSelection,
    Incomplete,
}

pub const MAX_ENABLED: usize = 4096;

fn canonical(ids: &[ChoiceId]) -> bool {
    !ids.is_empty()
        && ids.len() <= MAX_ENABLED
        && ids.windows(2).all(|pair| pair[0] < pair[1])
}

/// A fail-sticky cursor over recorded choices. Successful selection is
/// merely a proposal: the runtime must revalidate eligibility at dispatch.
/// Call from a single serialized runtime decision boundary.
pub struct ChoiceCursor<'a, 'record> {
    expected: &'a [RecordedChoice<'record>],
    next: usize,
    last_time: Option<u64>,
    failure: Option<ChoiceFailure>,
}

impl<'a, 'record> ChoiceCursor<'a, 'record> {
    pub fn new(expected: &'a [RecordedChoice<'record>]) -> Self {
        Self {
            expected,
            next: 0,
            last_time: None,
            failure: None,
        }
    }

    pub fn position(&self) -> usize {
        self.next
    }

    pub fn select(&mut self, time: u64, enabled: &[ChoiceId]) -> Result<ChoiceId, ChoiceFailure> {
        if let Some(failure) = self.failure {
            return Err(failure);
        }
        let result = self.check(time, enabled);
        match result {
            Ok(selected) => {
                self.next += 1;
                self.last_time = Some(time);
                Ok(selected)
            }
            Err(failure) => {
                self.failure = Some(failure);
                Err(failure)
            }
        }
    }

    fn check(&self, time: u64, enabled: &[ChoiceId]) -> Result<ChoiceId, ChoiceFailure> {
        let record = self.expected.get(self.next).ok_or(ChoiceFailure::Missing)?;
        if !canonical(enabled) || !canonical(record.enabled) {
            return Err(ChoiceFailure::InvalidEnabledSet);
        }
        if self.last_time.is_some_and(|previous| time < previous) {
            return Err(ChoiceFailure::TimeRegression);
        }
        if time != record.time {
            return Err(ChoiceFailure::DivergentTime);
        }
        if enabled != record.enabled {
            return Err(ChoiceFailure::DivergentEnabledSet);
        }
        if enabled.binary_search(&record.selected).is_err() {
            return Err(ChoiceFailure::IllegalSelection);
        }
        Ok(record.selected)
    }

    pub fn finish(self) -> Result<(), ChoiceFailure> {
        if let Some(failure) = self.failure {
            return Err(failure);
        }
        if self.next != self.expected.len() {
            return Err(ChoiceFailure::Incomplete);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: ChoiceId = ChoiceId {
        actor: 1,
        generation: 1,
        operation: 1,
    };
    const B: ChoiceId = ChoiceId {
        actor: 1,
        generation: 2,
        operation: 1,
    };

    #[test]
    fn exact_choice_and_generation() {
        let enabled = [A, B];
        let records = [RecordedChoice {
            time: 7,
            enabled: &enabled,
            selected: B,
        }];
        let mut cursor = ChoiceCursor::new(&records);
        assert_eq!(cursor.select(7, &enabled), Ok(B));
        assert_eq!(cursor.finish(), Ok(()));
        let mut cursor = ChoiceCursor::new(&records);
        assert_eq!(
            cursor.select(7, &[A]),
            Err(ChoiceFailure::DivergentEnabledSet)
        );
        assert_eq!(
            cursor.select(7, &enabled),
            Err(ChoiceFailure::DivergentEnabledSet)
        );
        assert_eq!(cursor.position(), 0);
    }

    #[test]
    fn invalid_sets_and_illegal_choices() {
        let enabled = [A, B];
        for invalid in [&[][..], &[B, A], &[A, A]] {
            let records = [RecordedChoice {
                time: 0,
                enabled: &enabled,
                selected: A,
            }];
            assert_eq!(
                ChoiceCursor::new(&records).select(0, invalid),
                Err(ChoiceFailure::InvalidEnabledSet)
            );
        }
        let records = [RecordedChoice {
            time: 0,
            enabled: &[A],
            selected: B,
        }];
        assert_eq!(
            ChoiceCursor::new(&records).select(0, &[A]),
            Err(ChoiceFailure::IllegalSelection)
        );
    }

    #[test]
    fn incomplete_extra_and_regressing_time() {
        let records = [
            RecordedChoice {
                time: 2,
                enabled: &[A],
                selected: A,
            },
            RecordedChoice {
                time: 1,
                enabled: &[A],
                selected: A,
            },
        ];
        let mut cursor = ChoiceCursor::new(&records);
        assert_eq!(cursor.select(2, &[A]), Ok(A));
        assert_eq!(cursor.select(1, &[A]), Err(ChoiceFailure::TimeRegression));
        assert_eq!(cursor.position(), 1);
        assert_eq!(
            ChoiceCursor::new(&records).finish(),
            Err(ChoiceFailure::Incomplete)
        );
        assert_eq!(
            ChoiceCursor::new(&[]).select(0, &[A]),
            Err(ChoiceFailure::Missing)
        );
    }
}
