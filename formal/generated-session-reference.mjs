// Independent host reference for generated session scenarios.
function generatedSessions(){
  const kinds=["match","denial","missing-event","wrong-choice","duplicate-begin","stale-ticket","incomplete"];
  let tested=0,accepted=0,rejected=0,steps=0;const coverage=Object.fromEntries(kinds.map(k=>[k,0]));
  function next(s){return (Math.imul(s,1664525)+1013904223)>>>0}
  function actual(count,actions){
    let committed=0,pending=null,failure=null;
    for(const a of actions){
      if(failure)continue;
      if(a.kind==="begin"){if(pending!==null||committed===count){failure="phase";continue}pending={step:committed,id:a.id}}
      else if(a.kind==="deny"){failure=pending?"denied":"phase"}
      else if(a.kind==="complete"){
        if(!pending){failure="phase";continue}
        if(a.step!==pending.step||a.id!==pending.id){failure="ticket";continue}
        if(a.events!==1){failure="observation";continue}
        committed++;pending=null;
      }
    }
    return {committed,failure:failure||(pending||committed!==count?"incomplete":null)};
  }
  for(let seed=0;seed<2048;seed++){
    let rng=next(seed),count=rng%15+1;rng=next(rng);let bad=rng%count,mode=seed%7;
    let actions=[],expected=null,committed=count;
    for(let i=0;i<count;i++){
      rng=next(rng);const id=rng&1;
      actions.push({kind:"begin",id});steps++;
      if(i===bad&&mode!==0&&!(mode===5&&i===0)){
        committed=i;
        switch(mode){
          case 1:actions.push({kind:"deny"});expected="denied";break;
          case 2:actions.push({kind:"complete",step:i,id,events:0});expected="observation";break;
          case 3:actions.push({kind:"complete",step:i,id:id^1,events:1});expected="ticket";break;
          case 4:actions.push({kind:"begin",id});expected="phase";break;
          case 5:actions.push({kind:"complete",step:i-1,id,events:1});expected="ticket";break;
          case 6:expected="incomplete";break;
        }
        if(mode!==6)actions.push({kind:"complete",step:i,id,events:1});
        break;
      }
      actions.push({kind:"complete",step:i,id,events:1});
    }
    const result=actual(count,actions);
    if(result.committed!==committed||result.failure!==expected)throw Error("seed "+seed);
    coverage[kinds[mode]]++;tested++;if(expected)rejected++;else accepted++;
  }
  return {scope:"serialized host reference, not Rust execution",tested,accepted,rejected,steps,coverage};
}
console.log(JSON.stringify(generatedSessions(),null,2));
