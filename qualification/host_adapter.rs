//! Artifact-driven host integration. This is not a compiled Atto guest.
mod actor_adt_data_wire_v1;
mod actor_adt_mailbox_v1;
mod phase_locked_interval;
mod phase_locked_release;
mod virtual_timer_host;

use actor_adt_data_wire_v1::{encode as encode_value, Value};
use actor_adt_mailbox_v1::{Mailbox, PollOutcome, ReplayHead};
use atto_replay::adapter::{replay, AdapterFailure, Boundary, Failure, Matched, RuntimeAdapter};
use atto_replay::artifact::{encode, Artifact, Step, Terminal};
use atto_replay::choice::ChoiceId;
use atto_replay::session::SessionFailure;
use atto_replay::sha256::sha256;
use atto_replay::Event;
use virtual_timer_host::{Receipt, VirtualTimerHost};

const RESPONSE: ChoiceId = ChoiceId {
    actor: 1,
    generation: 1,
    operation: 1,
};
const TIMEOUT: ChoiceId = ChoiceId {
    actor: 1,
    generation: 1,
    operation: 2,
};

struct Host {
    mailbox: Mailbox,
    clock: VirtualTimerHost,
    winner: Option<ChoiceId>,
    terminals: usize,
    faulty: bool,
    calls: usize,
}

impl Host {
    fn new(faulty: bool) -> Self {
        let mut mailbox = Mailbox::new(1, 15).unwrap();
        let ticket = mailbox.reserve(&encode_value(&Value::SomeOk(42)).unwrap()).unwrap();
        mailbox.commit(&ticket).unwrap();
        let mut clock = VirtualTimerHost::new(0, 1).unwrap();
        assert_eq!(clock.arm_at(100), Ok(1));
        assert_eq!(clock.advance_to(100, &mut []), Ok(0));
        Self { mailbox, clock, winner: None, terminals: 0, faulty, calls: 0 }
    }

    fn eligible(&self) -> Result<Vec<ChoiceId>, AdapterFailure> {
        let mut choices = Vec::new();
        if self.mailbox.replay_head() != ReplayHead::OpenEmpty {
            if self.mailbox.replay_head() != (ReplayHead::Message {
                serial: 1,
                value: &Value::SomeOk(42),
            }) {
                return Err(AdapterFailure::Inconclusive);
            }
            choices.push(RESPONSE);
        }
        match self.clock.next_due_at(100).map_err(|_| AdapterFailure::Inconclusive)? {
            Some(Receipt { id: 1, deadline_ns: 100, observed_ns: 100 }) => choices.push(TIMEOUT),
            Some(_) => return Err(AdapterFailure::Inconclusive),
            None if self.clock.pending() != 0 => return Err(AdapterFailure::Inconclusive),
            None => {}
        }
        Ok(choices)
    }

    fn execute(&mut self, choice: ChoiceId) -> Result<Vec<Event<'static>>, AdapterFailure> {
        if !self.eligible()?.contains(&choice) {
            return Err(AdapterFailure::Denied);
        }
        let kind = if choice == RESPONSE {
            match self.mailbox.replay_poll(ReplayHead::Message {
                serial: 1,
                value: &Value::SomeOk(42),
            }) {
                Ok(PollOutcome::Message(Value::SomeOk(42))) => "response",
                _ => return Err(AdapterFailure::Denied),
            }
        } else {
            let receipt = Receipt { id: 1, deadline_ns: 100, observed_ns: 100 };
            if self.clock.replay_one(100, receipt) != Ok(receipt) {
                return Err(AdapterFailure::Denied);
            }
            "timeout"
        };
        let value = if self.winner.is_none() {
            self.winner = Some(choice);
            self.terminals += 1;
            "first-terminal"
        } else if self.faulty && self.winner == Some(TIMEOUT) && choice == RESPONSE {
            self.terminals += 1;
            "duplicate-terminal"
        } else {
            "ignored-late"
        };
        Ok(vec![Event { actor: "request-1", kind, value }])
    }
}

impl RuntimeAdapter for Host {
    fn boundary(&mut self) -> Result<Boundary, AdapterFailure> {
        self.calls += 1;
        let enabled = self.eligible()?;
        if enabled.is_empty() {
            if self.mailbox.stats().bytes != 0 || self.clock.pending() != 0 || self.winner.is_none() {
                return Err(AdapterFailure::Inconclusive);
            }
            Ok(Boundary::Terminal(if self.terminals == 1 { Terminal::Pass } else { Terminal::Fail }))
        } else {
            Ok(Boundary::Ready { time: self.clock.now_ns() as u64, enabled })
        }
    }

    fn dispatch(&mut self, choice: ChoiceId) -> Result<Vec<Event<'_>>, AdapterFailure> {
        self.execute(choice)
    }
}

// Capture from an independent first execution, rather than hand-author a trace.
fn record(order: [ChoiceId; 2], faulty: bool, build: [u8; 32]) -> Artifact<'static> {
    let mut host = Host::new(faulty);
    let mut steps = Vec::new();
    for selected in order {
        let Boundary::Ready { time, enabled } = host.boundary().unwrap() else {
            panic!("early terminal");
        };
        let events = host.execute(selected).unwrap();
        steps.push(Step { time, enabled, selected, events });
    }
    let Boundary::Terminal(terminal) = host.boundary().unwrap() else {
        panic!("extra boundary");
    };
    Artifact { build, terminal, steps }
}

#[test]
fn captured_artifact_replays_order_dependent_failure_and_repair() {
    // Fixture identity is the actual local test executable, not a production manifest.
    let build = sha256(&std::fs::read(std::env::current_exe().unwrap()).unwrap());
    for faulty in [false, true] {
        for order in [[RESPONSE, TIMEOUT], [TIMEOUT, RESPONSE]] {
            let artifact = record(order, faulty, build);
            let should_fail = faulty && order[0] == TIMEOUT;
            assert_eq!(artifact.terminal, if should_fail { Terminal::Fail } else { Terminal::Pass });
            let bytes = encode(&artifact).unwrap();
            let digest = sha256(&bytes);
            for _ in 0..2 {
                let mut host = Host::new(faulty);
                assert_eq!(
                    replay(&bytes, &build, &digest, &mut host),
                    Ok(if should_fail { Matched::ReproducedFailure } else { Matched::Passed })
                );
                assert_eq!(host.calls, 3);
                assert_eq!(host.terminals, if should_fail { 2 } else { 1 });
            }
            let mut denied = Host::new(faulty);
            let mut altered = bytes.clone();
            altered[0] ^= 1;
            assert_eq!(replay(&altered, &build, &digest, &mut denied), Err(Failure::Integrity));
            assert_eq!(denied.calls, 0);
            if should_fail {
                let mut repaired = Host::new(false);
                assert_eq!(
                    replay(&bytes, &build, &digest, &mut repaired),
                    Err(Failure::Session(SessionFailure::Observation { step: 1, event: 0 }))
                );
                assert_eq!(repaired.terminals, 1);
            }
            let mut changed = artifact;
            changed.steps[0].events[0].value = "incorrect-observation";
            let changed_bytes = encode(&changed).unwrap();
            let mut diverged = Host::new(faulty);
            assert_eq!(
                replay(&changed_bytes, &build, &sha256(&changed_bytes), &mut diverged),
                Err(Failure::Session(SessionFailure::Observation { step: 0, event: 0 }))
            );
            assert_eq!(diverged.calls, 1);
        }
    }
}
