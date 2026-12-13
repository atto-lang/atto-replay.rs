//! Serialized runtime adapter contract for decoded artifacts.
//! An adapter is responsible for independent build verification, actual guest
//! dispatch, and observation provenance. This driver does not attest execution.
use crate::artifact::{decode, Error as ArtifactError, Terminal};
use crate::choice::{ChoiceId, RecordedChoice};
use crate::session::{ReplaySession, SessionFailure};
use crate::Event;

#[derive(Debug, PartialEq, Eq)]
pub enum Boundary {
    Ready { time: u64, enabled: Vec<ChoiceId> },
    Terminal(Terminal),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdapterFailure {
    Unsupported,
    Denied,
    Inconclusive,
}

pub trait RuntimeAdapter {
    /// Compute actual eligibility or terminal state, never copy recorded choices.
    fn boundary(&mut self) -> Result<Boundary, AdapterFailure>;

    /// Revalidate and execute the proposed choice at the runtime boundary.
    /// A denial or partial execution must stop replay; no retry is authorized.
    fn dispatch(&mut self, choice: ChoiceId) -> Result<Vec<Event<'_>>, AdapterFailure>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Artifact(ArtifactError),
    Session(SessionFailure),
    Adapter(AdapterFailure),
    EarlyTerminal,
    ExtraBoundary,
    TerminalMismatch,
}

/// A match is distinct from a successful guest verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Matched {
    Passed,
    ReproducedFailure,
}

/// Drive an independently prepared runtime from a bounded, versioned artifact.
/// The expected build identity must be established by the caller, not the file.
/// Integrity/authenticity and cross-session physical quiescence are external
/// prerequisites; a matching adapter transcript does not prove them.
pub fn replay(
    bytes: &[u8],
    expected_build: &[u8; 32],
    runtime: &mut impl RuntimeAdapter,
) -> Result<Matched, Failure> {
    let artifact = decode(bytes, expected_build).map_err(Failure::Artifact)?;
    let choices: Vec<_> = artifact
        .steps
        .iter()
        .map(|step| RecordedChoice {
            time: step.time,
            enabled: &step.enabled,
            selected: step.selected,
        })
        .collect();
    let observations: Vec<_> = artifact
        .steps
        .iter()
        .map(|step| step.events.as_slice())
        .collect();
    let mut session = ReplaySession::new(&choices, &observations).map_err(Failure::Session)?;
    for _ in &artifact.steps {
        let Boundary::Ready { time, enabled } =
            runtime.boundary().map_err(Failure::Adapter)?
        else {
            return Err(Failure::EarlyTerminal);
        };
        let ticket = session.begin(time, &enabled).map_err(Failure::Session)?;
        let actual = runtime.dispatch(ticket.choice).map_err(Failure::Adapter)?;
        session
            .complete(ticket, &actual)
            .map_err(Failure::Session)?;
    }
    session.finish().map_err(Failure::Session)?;
    let Boundary::Terminal(terminal) = runtime.boundary().map_err(Failure::Adapter)? else {
        return Err(Failure::ExtraBoundary);
    };
    if terminal != artifact.terminal {
        return Err(Failure::TerminalMismatch);
    }
    Ok(match terminal {
        Terminal::Pass => Matched::Passed,
        Terminal::Fail => Matched::ReproducedFailure,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artifact::{encode, Artifact, Step};

    const A: ChoiceId = ChoiceId {
        actor: 1,
        generation: 2,
        operation: 3,
    };
    const BUILD: [u8; 32] = [7; 32];

    fn fixture(terminal: Terminal) -> Vec<u8> {
        encode(&Artifact {
            build: BUILD,
            terminal,
            steps: vec![Step {
                time: 9,
                enabled: vec![A],
                selected: A,
                events: vec![Event {
                    actor: "a",
                    kind: "test",
                    value: "observed",
                }],
            }],
        })
        .unwrap()
    }

    struct Stub {
        calls: usize,
        dispatches: usize,
        mode: u8,
    }

    impl RuntimeAdapter for Stub {
        fn boundary(&mut self) -> Result<Boundary, AdapterFailure> {
            self.calls += 1;
            if self.mode == 1 || (self.calls == 2 && self.mode != 2) {
                return Ok(Boundary::Terminal(if self.mode == 3 {
                    Terminal::Pass
                } else {
                    Terminal::Fail
                }));
            }
            Ok(Boundary::Ready {
                time: if self.mode == 4 { 10 } else { 9 },
                enabled: vec![A],
            })
        }

        fn dispatch(&mut self, choice: ChoiceId) -> Result<Vec<Event<'_>>, AdapterFailure> {
            assert_eq!(choice, A);
            self.dispatches += 1;
            if self.mode == 5 {
                return Err(AdapterFailure::Denied);
            }
            Ok(vec![Event {
                actor: "a",
                kind: "test",
                value: if self.mode == 6 { "different" } else { "observed" },
            }])
        }
    }

    #[test]
    fn requires_actual_boundary_observations_and_terminal_match() {
        let bytes = fixture(Terminal::Fail);
        let cases = [
            (0, Ok(Matched::ReproducedFailure), 2, 1),
            (1, Err(Failure::EarlyTerminal), 1, 0),
            (2, Err(Failure::ExtraBoundary), 2, 1),
            (3, Err(Failure::TerminalMismatch), 2, 1),
            (
                4,
                Err(Failure::Session(SessionFailure::Choice(
                    crate::choice::ChoiceFailure::DivergentTime,
                ))),
                1,
                0,
            ),
            (5, Err(Failure::Adapter(AdapterFailure::Denied)), 1, 1),
            (
                6,
                Err(Failure::Session(SessionFailure::Observation {
                    step: 0,
                    event: 0,
                })),
                1,
                1,
            ),
        ];
        for (mode, expected, calls, dispatches) in cases {
            let mut runtime = Stub { calls: 0, dispatches: 0, mode };
            assert_eq!(replay(&bytes, &BUILD, &mut runtime), expected);
            assert_eq!((runtime.calls, runtime.dispatches), (calls, dispatches));
        }
    }

    #[test]
    fn wrong_build_never_invokes_runtime() {
        let mut runtime = Stub { calls: 0, dispatches: 0, mode: 0 };
        assert_eq!(
            replay(&fixture(Terminal::Fail), &[8; 32], &mut runtime),
            Err(Failure::Artifact(ArtifactError::Identity))
        );
        assert_eq!((runtime.calls, runtime.dispatches), (0, 0));
    }

    #[test]
    fn passing_terminal_is_not_reproduced_failure() {
        let mut runtime = Stub { calls: 0, dispatches: 0, mode: 3 };
        assert_eq!(
            replay(&fixture(Terminal::Pass), &BUILD, &mut runtime),
            Ok(Matched::Passed)
        );
    }
}
