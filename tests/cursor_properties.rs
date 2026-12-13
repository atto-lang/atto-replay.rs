use atto_replay::{first_difference, read_trace, Divergence, ReplayCursor};

// Versioned, deterministic host test generator; not a guest schedule.
fn next(state: &mut u32) -> u32 {
    *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    *state
}

fn trace(ids: &[u32]) -> String {
    ids.iter()
        .enumerate()
        .map(|(index, id)| format!("{index}\ta{}\tevent\t{}\n", id % 3, id / 3))
        .collect::<Vec<_>>()
        .concat()
}

#[test]
fn generated_replay_cases_agree_with_independent_oracle() {
    for seed in 0..4096_u32 {
        let mut rng = seed;
        let length = (next(&mut rng) % 33) as usize;
        let expected: Vec<_> = (0..length).map(|_| next(&mut rng) % 97).collect();
        let mut observed = expected.clone();
        match seed % 5 {
            0 => {}
            1 => {
                if !observed.is_empty() {
                    let index = next(&mut rng) as usize % observed.len();
                    observed[index] = (observed[index] + 1) % 97;
                }
            }
            2 => {
                if !observed.is_empty() {
                    let index = next(&mut rng) as usize % observed.len();
                    observed.truncate(index);
                }
            }
            3 => observed.push(next(&mut rng) % 97),
            _ => {
                if observed.len() >= 2 {
                    observed.swap(0, 1);
                }
            }
        }
        let witness = (0..expected.len().max(observed.len()))
            .find(|&i| expected.get(i) != observed.get(i));
        let expected_text = trace(&expected);
        let observed_text = trace(&observed);
        let a = read_trace(&expected_text).unwrap();
        let b = read_trace(&observed_text).unwrap();
        assert_eq!(first_difference(&a, &b), witness, "seed={seed}");
        let mut cursor = ReplayCursor::new(&a);
        for event in &b {
            if let Err(failure) = cursor.observe(event) {
                assert_eq!(Some(failure.index), witness, "seed={seed}");
                let position = cursor.position();
                assert!(cursor.peek().is_none());
                assert_eq!(cursor.observe(event), Err(Divergence { index: position }));
                assert_eq!(cursor.position(), position);
                break;
            }
        }
        assert_eq!(
            cursor.finish().err().map(|failure| failure.index),
            witness,
            "seed={seed}"
        );
    }
}
