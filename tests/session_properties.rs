use atto_replay::choice::{ChoiceId, RecordedChoice};
use atto_replay::session::{ReplaySession, SessionFailure};
use atto_replay::Event;

const ACTOR: ChoiceId = ChoiceId {
    actor: 1,
    generation: 1,
    operation: 1,
};
const OTHER: ChoiceId = ChoiceId {
    actor: 1,
    generation: 2,
    operation: 1,
};

fn next(state: &mut u32) -> u32 {
    *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    *state
}

#[test]
fn generated_sessions_commit_only_matching_batches() {
    for seed in 0..2048_u32 {
        let mut rng = seed;
        let count = (next(&mut rng) % 15 + 1) as usize;
        let bad_step = next(&mut rng) as usize % count;
        let mode = seed % 7;
        let enabled = [ACTOR, OTHER];
        let choices: Vec<_> = (0..count)
            .map(|step| RecordedChoice {
                time: step as u64,
                enabled: &enabled,
                selected: if next(&mut rng) & 1 == 0 {
                    ACTOR
                } else {
                    OTHER
                },
            })
            .collect();
        let event = [Event {
            actor: "a",
            kind: "observed",
            value: "ok",
        }];
        let batches: Vec<&[Event<'_>]> = (0..count).map(|_| event.as_slice()).collect();
        let mut session = ReplaySession::new(&choices, &batches).unwrap();
        let mut previous = None;
        let mut expected_failure = None;
        for (step, record) in choices.iter().enumerate() {
            assert_eq!(session.committed(), step, "seed={seed}");
            let ticket = session.begin(record.time, &enabled).unwrap();
            if mode == 1 && step == bad_step {
                expected_failure = Some(SessionFailure::DispatchDenied);
                assert_eq!(session.denied().err(), expected_failure);
            } else if mode == 2 && step == bad_step {
                expected_failure = Some(SessionFailure::Observation { step, event: 0 });
                assert_eq!(session.complete(ticket, &[]).err(), expected_failure);
            } else if mode == 3 && step == bad_step {
                expected_failure = Some(SessionFailure::WrongCompletion);
                let mut wrong = ticket;
                wrong.choice = if ticket.choice == ACTOR { OTHER } else { ACTOR };
                assert_eq!(session.complete(wrong, &event).err(), expected_failure);
            } else if mode == 4 && step == bad_step {
                expected_failure = Some(SessionFailure::UnexpectedPhase);
                assert_eq!(session.begin(record.time, &enabled).err(), expected_failure);
            } else if mode == 5 && step == bad_step && step > 0 {
                expected_failure = Some(SessionFailure::WrongCompletion);
                assert_eq!(session.complete(previous.unwrap(), &event).err(), expected_failure);
            } else if mode == 6 && step == bad_step {
                break;
            } else {
                session.complete(ticket, &event).unwrap();
                previous = Some(ticket);
                continue;
            }
            assert_eq!(session.committed(), step, "seed={seed}");
            assert_eq!(session.complete(ticket, &event).err(), expected_failure);
            break;
        }
        if mode == 6 {
            expected_failure = Some(SessionFailure::Incomplete);
        }
        assert_eq!(session.finish().err(), expected_failure, "seed={seed}");
    }
}
