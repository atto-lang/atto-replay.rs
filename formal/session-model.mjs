// Abstract replay session: not Rust execution or runtime proof.
function model(){
  const ops=["begin","begin-invalid","deny","complete-current","complete-stale","complete-wrong","complete-short","complete-extra","finish"];
  function transition(s,op,m=""){
    if(s.error && m!=="retry")return s;
    if(s.done)return s;
    const fail=error=>({...s,error});
    if(op==="begin"||op==="begin-invalid"){
      if(s.pending||s.count===2||op==="begin-invalid")return fail("choice");
      return {...s,pending:true,error:"",count:s.count+(m==="commit-proposal"?1:0)};
    }
    if(op==="finish"){
      if((s.pending||s.count!==2)&&m!=="prefix-pass")return fail("incomplete");
      return {...s,done:true,error:""};
    }
    if(!s.pending)return fail("phase");
    if(op==="deny")return m==="ignore-denial"?{...s,pending:false,error:""}:fail("denial");
    if(op==="complete-wrong")return fail("ticket");
    if(op==="complete-stale"&&m!=="ignore-step")return fail("ticket");
    if((op==="complete-short"||op==="complete-extra")&&m!=="ignore-observation")return fail("observation");
    return {...s,pending:false,error:"",count:s.count+1};
  }
  const initial={count:0,pending:false,error:"",done:false};
  function bad(s,n,op){
    if(s.error&&JSON.stringify(s)!==JSON.stringify(n))return true;
    if(n.count!==s.count+(op==="complete-current"&&s.pending&&!s.error&&!s.done?1:0))return true;
    if(n.done&&!s.done&&(s.count!==2||s.pending||s.error||op!=="finish"))return true;
    if(!s.error&&!s.done&&s.pending&&["deny","complete-stale","complete-wrong","complete-short","complete-extra"].includes(op)&&!n.error)return true;
    return false;
  }
  const todo=[initial],seen=new Set([JSON.stringify(initial)]);
  const mutations=["retry","commit-proposal","prefix-pass","ignore-denial","ignore-step","ignore-observation"],witnesses=Object.fromEntries(mutations.map(x=>[x,0]));
  let edges=0;
  for(let i=0;i<todo.length;i++){
    const s=todo[i];
    for(const op of ops){
      const n=transition(s,op);edges++;
      if(bad(s,n,op))throw Error("invariant "+op);
      const k=JSON.stringify(n);if(!seen.has(k)){seen.add(k);todo.push(n)}
      for(const m of mutations)if(bad(s,transition(s,op,m),op))witnesses[m]++;
    }
  }
  if(Object.values(witnesses).some(x=>!x))throw Error("mutation not caught");
  return {scope:"finite serialized session model; two steps, repeated logical identity",states:seen.size,edges,witnesses};
}
console.log(JSON.stringify(model(), null, 2));
