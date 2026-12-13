//! Serialized adapter protocol: a selected choice is not a committed transition.
use crate::choice::{ChoiceCursor, ChoiceFailure, ChoiceId, RecordedChoice};
use crate::{first_difference, Event};

pub const MAX_STEPS: usize = 65_536;
pub const MAX_EVENTS_PER_STEP: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionFailure {
    InvalidShape,
    Budget,
    Choice(ChoiceFailure),
    UnexpectedPhase,
    DispatchDenied,
    WrongCompletion,
    Observation { step: usize, event: usize },
    Incomplete,
}

/// The runtime owns dispatch and supplies actual observations after completion.
/// A failed or denied transition is terminal. No retry/rollback is implied.
pub struct ReplaySession<'a, 'record, 'event> {
    choices: ChoiceCursor<'a, 'record>,
    observations: &'a [&'a [Event<'event>]],
    committed: usize,
    pending: Option<ChoiceId>,
    failure: Option<SessionFailure>,
}

impl<'a, 'record, 'event> ReplaySession<'a, 'record, 'event> {
    pub fn new(
        choices: &'a [RecordedChoice<'record>],
        observations: &'a [&'a [Event<'event>]],
    ) -> Result<Self, SessionFailure> {
        if choices.len() != observations.len() {
            return Err(SessionFailure::InvalidShape);
        }
        if choices.len() > MAX_STEPS
            || observations.iter().any(|events| events.len() > MAX_EVENTS_PER_STEP)
        {
            return Err(SessionFailure::Budget);
        }
        Ok(Self {
            choices: ChoiceCursor::new(choices),
            observations,
            committed: 0,
            pending: None,
            failure: None,
        })
    }

    pub fn committed(&self) -> usize {
        self.committed
    }

    fn reject<T>(&mut self, failure: SessionFailure) -> Result<T, SessionFailure> {
        let first = *self.failure.get_or_insert(failure);
        Err(first)
    }

    /// Propose a choice; caller must still validate runtime dispatch eligibility.
    pub fn begin(&mut self, time: u64, enabled: &[ChoiceId]) -> Result<ChoiceId, SessionFailure> {
        if let Some(failure) = self.failure {
            return Err(failure);
        }
        if self.pending.is_some() {
            return self.reject(SessionFailure::UnexpectedPhase);
        }
        match self.choices.select(time, enabled) {
            Ok(choice) => {
                self.pending = Some(choice);
                Ok(choice)
            }
            Err(failure) => self.reject(SessionFailure::Choice(failure)),
        }
    }

    /// Call when a proposed dispatch could not execute. This cannot be retried.
    pub fn denied(&mut self) -> Result<(), SessionFailure> {
        let failure = if self.pending.is_some() {
            SessionFailure::DispatchDenied
        } else {
            SessionFailure::UnexpectedPhase
        };
        self.reject(failure)
    }

    /// Commit only the exact proposed transition and its full observation batch.
    pub fn complete(
        &mut self,
        choice: ChoiceId,
        actual: &[Event<'_>],
    ) -> Result<(), SessionFailure> {
        if let Some(failure) = self.failure {
            return Err(failure);
        }
        match self.pending {
            None => return self.reject(SessionFailure::UnexpectedPhase),
            Some(expected) if expected != choice => {
                return self.reject(SessionFailure::WrongCompletion);
            }
            Some(_) => {}
        }
        if actual.len() > MAX_EVENTS_PER_STEP {
            return self.reject(SessionFailure::Budget);
        }
        if let Some(event) = first_difference(self.observations[self.committed], actual) {
            return self.reject(SessionFailure::Observation {
                step: self.committed,
                event,
            });
        }
        self.committed += 1;
        self.pending = None;
        Ok(())
    }

    pub fn finish(self) -> Result<(), SessionFailure> {
        if let Some(failure) = self.failure {
            return Err(failure);
        }
        if self.pending.is_some() || self.committed != self.observations.len() {
            return Err(SessionFailure::Incomplete);
        }
        self.choices.finish().map_err(SessionFailure::Choice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read_trace;

    const A: ChoiceId = ChoiceId { actor: 1, generation: 1, operation: 1 };
    const B: ChoiceId = ChoiceId { actor: 1, generation: 2, operation: 1 };

    #[test]
    fn proposal_is_not_completion() {
        let choices = [RecordedChoice { time: 0, enabled: &[A], selected: A }];
        let events = read_trace("0\ta\tdeliver\t1").unwrap();
        let observations = [events.as_slice()];
        let mut session = ReplaySession::new(&choices, &observations).unwrap();
        assert_eq!(session.begin(0, &[A]), Ok(A));
        assert_eq!(session.committed(), 0);
        assert_eq!(session.finish(), Err(SessionFailure::Incomplete));
        let mut session = ReplaySession::new(&choices, &observations).unwrap();
        assert_eq!(session.begin(0, &[A]), Ok(A));
        assert_eq!(session.complete(A, &events), Ok(()));
        assert_eq!(session.committed(), 1);
        assert_eq!(session.finish(), Ok(()));
    }

    #[test]
    fn denial_and_wrong_generation_are_terminal() {
        let choices = [RecordedChoice { time: 0, enabled: &[A], selected: A }];
        let observations: [&[Event<'_>]; 1] = [&[]];
        let mut session = ReplaySession::new(&choices, &observations).unwrap();
        assert_eq!(session.begin(0, &[A]), Ok(A));
        assert_eq!(session.denied(), Err(SessionFailure::DispatchDenied));
        assert_eq!(session.complete(A, &[]), Err(SessionFailure::DispatchDenied));
        assert_eq!(session.committed(), 0);
        assert_eq!(session.finish(), Err(SessionFailure::DispatchDenied));
        let mut session = ReplaySession::new(&choices, &observations).unwrap();
        assert_eq!(session.begin(0, &[A]), Ok(A));
        assert_eq!(session.complete(B, &[]), Err(SessionFailure::WrongCompletion));
        assert_eq!(session.committed(), 0);
    }

    #[test]
    fn observation_boundary_and_duplicate_begin_fail_closed() {
        let choices = [RecordedChoice { time: 0, enabled: &[A], selected: A }];
        let events = read_trace("0\ta\tdeliver\t1").unwrap();
        let observations = [events.as_slice()];
        let mut session = ReplaySession::new(&choices, &observations).unwrap();
        assert_eq!(session.begin(0, &[A]), Ok(A));
        let mismatch = SessionFailure::Observation { step: 0, event: 0 };
        assert_eq!(session.complete(A, &[]), Err(mismatch));
        assert_eq!(session.complete(A, &events), Err(mismatch));
        assert_eq!(session.finish(), Err(mismatch));
        let mut session = ReplaySession::new(&choices, &observations).unwrap();
        assert_eq!(session.begin(0, &[A]), Ok(A));
        assert_eq!(session.begin(0, &[A]), Err(SessionFailure::UnexpectedPhase));
        assert_eq!(session.committed(), 0);
    }
}
