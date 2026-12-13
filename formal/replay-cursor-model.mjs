// Bounded abstract replay cursor model. Does not execute Rust or a guest runtime.
function checkReplayCursorModel() {
  const fail = (ok, message) => { if (!ok) throw new Error(message); };
  const traces = [[]];
  for (let len = 1; len <= 4; len++) {
    for (let k = 0; k < 4 ** len; k++) {
      let code = k;
      const trace = [];
      for (let i = 0; i < len; i++) {
        trace.push(code % 4);
        code = Math.floor(code / 4);
      }
      traces.push(trace);
    }
  }
  const counts = { traces: traces.length, pairs: 0, transitions: 0, stickyChecks: 0, mutants: { reset: 0, allowPrefix: 0, allowExtra: 0, skipMismatch: 0 } };
  const finish = (state, len) => state.failure !== null ? state.failure : state.next === len ? null : state.next;
  const step = (state, expected, event, mode = "baseline") => {
    if (state.failure !== null && mode !== "reset") return state;
    const next = state.next;
    if (next < expected.length && expected[next] === event) return { next: next + 1, failure: null };
    if (mode === "allowExtra" && next === expected.length) return state;
    if (mode === "skipMismatch" && next < expected.length) return { next: next + 1, failure: null };
    return { next, failure: next };
  };
  for (const expected of traces) {
    for (const observed of traces) {
      let witness = null;
      for (let i = 0; i < Math.max(expected.length, observed.length); i++) {
        if (expected[i] !== observed[i]) { witness = i; break; }
      }
      let state = { next: 0, failure: null };
      for (const event of observed) {
        const old = state;
        state = step(state, expected, event);
        counts.transitions++;
        fail(state.next <= expected.length, "out of bounds");
        if (old.failure !== null) {
          fail(state.next === old.next && state.failure === old.failure, "non-sticky divergence");
          counts.stickyChecks++;
          const reset = step(old, expected, event, "reset");
          if (reset.failure !== old.failure || reset.next !== old.next) counts.mutants.reset++;
        }
        if (state.failure !== null) fail(state.failure === state.next, "failure index differs from position");
      }
      fail(finish(state, expected.length) === witness, "wrong first divergence");
      if (state.failure === null && state.next < expected.length) counts.mutants.allowPrefix++;
      for (const mode of ["allowExtra", "skipMismatch"]) {
        let mutant = { next: 0, failure: null };
        for (const event of observed) mutant = step(mutant, expected, event, mode);
        if (finish(mutant, expected.length) !== witness) counts.mutants[mode]++;
      }
      counts.pairs++;
    }
  }
  fail(counts.pairs === 116281, "incomplete pair census");
  for (const [name, count] of Object.entries(counts.mutants)) fail(count > 0, "mutation escaped: " + name);
  return counts;
}
console.log(JSON.stringify(checkReplayCursorModel()));
