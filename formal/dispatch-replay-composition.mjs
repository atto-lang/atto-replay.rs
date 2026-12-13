// Bounded abstract composition. Does not execute Rust, real workers, or guests.
function verifyDispatchReplay() {
  // Abstract serialized VM admission, two slots, two generations, two slices.
  // Replay supplies an observation constraint, never execution authority.
  const ids = Array.from({length:2}, (_,a)=>[1,2].flatMap(g=>[1,2].map(t=>`${a}:${g}:${t}`))).flat();
  const traces=[[]];
  for(let length=1;length<=3;length++)
    for(let value=0;value<ids.length**length;value++){
      let k=value; const trace=[];
      for(let i=0;i<length;i++){trace.push(ids[k%ids.length]);k=Math.floor(k/ids.length);}
      traces.push(trace);
    }
  const mutations=["replay-authorizes","ignore-divergence","consume-denied",
    "advance-on-mismatch","premature-close","stale-completion","double-claim",
    "ignore-generation","ignore-slice"];
  const id=(a,g,t)=>`${a}:${g}:${t}`;
  const initial=()=>({phase:"running",index:0,failed:false,
    actors:Array.from({length:2},()=>({g:1,t:1,state:"ready"}))});
  const actions=[{kind:"retire"},{kind:"close"},
    ...Array.from({length:2},(_,a)=>[{kind:"restart",a},
      ...[1,2].flatMap(g=>[1,2].flatMap(t=>
        [{kind:"propose",a,g,t},{kind:"complete",a,g,t}]))]).flat()];
  const same=(a,b)=>JSON.stringify(a)===JSON.stringify(b);
  function step(s,e,trace,mutant){
    const n={...s,actors:s.actors.map(a=>({...a}))};
    const old=s.actors[e.a],actor=n.actors[e.a];
    if(e.kind==="propose"){
      const matches=trace[s.index]===id(e.a,e.g,e.t);
      const eligible=s.phase==="running" &&
        (old.state==="ready" || (mutant==="double-claim" && old.state==="active")) &&
        (old.g===e.g || mutant==="ignore-generation") &&
        (old.t===e.t || mutant==="ignore-slice");
      if(s.failed && mutant!=="ignore-divergence") return s;
      if(!eligible && !(mutant==="replay-authorizes" && matches)){
        if(mutant==="consume-denied" && matches) n.index++;
        return n;
      }
      if(!matches){
        n.failed=true;
        if(mutant==="advance-on-mismatch") n.index++;
        return n;
      }
      actor.state="active"; n.index++;
    }else if(e.kind==="complete"){
      if(old.state!=="active" || (mutant!=="stale-completion" &&
        (old.g!==e.g || old.t!==e.t))) return s;
      if(s.phase==="running" && old.t===1){actor.state="ready";actor.t++;}
      else actor.state="done";
    }else if(e.kind==="restart"){
      if(s.phase!=="running" || old.state!=="done" || old.g!==1) return s;
      actor.g++;actor.t=1;actor.state="ready";
    }else if(e.kind==="retire"){
      if(s.phase!=="running") return s;
      n.phase="draining";
      for(const a of n.actors) if(a.state==="ready") a.state="done";
    }else if(e.kind==="close"){
      if(s.phase!=="draining" ||
        (mutant!=="premature-close" && s.actors.some(a=>a.state==="active"))) return s;
      n.phase="closed";
    }
    return n;
  }
  function check(s,e,n,trace){
    const old=s.actors[e.a],next=n.actors[e.a];
    if(n.index<0 || n.index>trace.length) return "trace-bound";
    if(s.failed && !n.failed) return "divergence-cleared";
    if(s.phase==="closed" && !same(s,n)) return "closed-state-mutated";
    if(n.phase==="closed" && n.actors.some(a=>a.state==="active")) return "closed-with-physical-debt";
    if(e.kind==="propose"){
      const eligible=!s.failed && s.phase==="running" && old.state==="ready"
        && old.g===e.g && old.t===e.t;
      const matches=trace[s.index]===id(e.a,e.g,e.t);
      if(!eligible && !same(s,n)) return "ineligible-proposal-mutated-state";
      if(eligible && matches && (n.index!==s.index+1 || next.state!=="active"))
        return "matching-eligible-proposal-not-committed";
      if(eligible && !matches && (!n.failed || n.index!==s.index || !same(s.actors,n.actors)))
        return "mismatch-committed-or-not-latched";
    }else{
      if(n.index!==s.index || n.failed!==s.failed) return "non-dispatch-consumed-trace";
      if(e.kind==="complete" && (old.state!=="active" || old.g!==e.g || old.t!==e.t)
        && !same(s,n)) return "stale-completion-mutated-state";
    }
    return null;
  }
  function explore(trace,mutant){
    const queue=[{s:initial(),history:[]}],seen=new Set([JSON.stringify(queue[0].s)]);
    let edges=0,accepted=0,denied=0,generationTwo=0,closed=0;
    for(let i=0;i<queue.length;i++){
      const {s,history}=queue[i];
      if(s.actors.some(a=>a.g===2)) generationTwo++;
      if(s.phase==="closed") closed++;
      for(const e of actions){
        const n=step(s,e,trace,mutant);edges++;
        if(same(s,n))denied++;else accepted++;
        const error=check(s,e,n,trace);
        if(error)return {error,trace,history:[...history,e],states:seen.size,edges};
        const k=JSON.stringify(n);
        if(!seen.has(k)){seen.add(k);queue.push({s:n,history:[...history,e]});}
      }
    }
    return {error:null,states:seen.size,edges,accepted,denied,generationTwo,closed};
  }
  const totals={traces:traces.length,states:0,edges:0,accepted:0,denied:0,generationTwo:0,closed:0};
  for(const trace of traces){
    const r=explore(trace,null);
    if(r.error) throw Error(JSON.stringify(r));
    for(const k of Object.keys(totals)) if(k!=="traces") totals[k]+=r[k];
  }
  if(totals.traces!==585 || !totals.generationTwo || !totals.closed)
    throw Error("incomplete bounded census");
  const witnesses={};
  for(const m of mutations){
    for(const trace of traces){
      const r=explore(trace,m);
      if(r.error){witnesses[m]=r;break;}
    }
    if(!witnesses[m])throw Error("mutation escaped: "+m);
  }
  return {totals,witnesses};
}
console.log(JSON.stringify(verifyDispatchReplay()));
