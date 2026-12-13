// Bounded schedule oracle for artifact-driven host qualification.
function verify(){
 const actions=["response","timeout"];
 const traces=[[]];for(let n=1;n<=4;n++){const old=traces.filter(x=>x.length===n-1);for(const t of old)for(const a of actions)traces.push([...t,a])}
 function run(trace,faulty,mutation=""){
  let pending=new Set(actions),winner=null,terminals=0;
  for(const a of trace){
   if(!pending.has(a))return "invalid";
   pending.delete(a);
   if(winner===null){winner=a;terminals++}
   else if(faulty&&(mutation==="both-orders"||winner==="timeout"&&a==="response"))terminals++;
  }
  if(pending.size&&mutation!=="accept-prefix")return "incomplete";
  return terminals===1?"pass":"fail";
 }
 let checked=0,counts={pass:0,fail:0,invalid:0,incomplete:0},mutants={"both-orders":0,"accept-prefix":0};
 for(const faulty of [false,true])for(const trace of traces){
  let expected=trace.length!==new Set(trace).size?"invalid":trace.length<2?"incomplete":faulty&&trace[0]==="timeout"?"fail":"pass";
  const result=run(trace,faulty);if(result!==expected)throw Error("oracle mismatch");
  counts[result]++;checked++;
  for(const m of Object.keys(mutants))if(run(trace,faulty,m)!==expected)mutants[m]++;
 }
 const failure=["timeout","response"];
 const subsequences=[[],["timeout"],["response"]];
 if(run(failure,true)!=="fail"||subsequences.some(t=>run(t,true)==="fail")||Object.values(mutants).some(x=>!x))throw Error("minimality or mutation");
 return {scope:"two eligible host events, complete schedules, length 0..4; not guest proof",checked,counts,mutants,oneDeletionMinimal:true};
}
console.log(JSON.stringify(verify(),null,2));
