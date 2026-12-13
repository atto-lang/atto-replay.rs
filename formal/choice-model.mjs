// Abstract choice boundary model; no production proof.
function checkChoiceModel() {
  const ids=[1,2,3], sets=[[],[1],[2],[3],[1,2],[1,3],[2,3],[1,2,3],[2,1],[1,1]];
  const records=[];
  for(const time of [0,1]) for(const enabled of sets) for(const selected of ids) records.push({time,enabled,selected});
  const canonical=a=>a.length>0&&a.every((v,i)=>i===0||a[i-1]<v);
  const same=(a,b)=>a.length===b.length&&a.every((v,i)=>v===b[i]);
  function step(s,record,time,enabled,mutant=""){
    if(s.failure&&mutant!=="reset")return {...s};
    let fail="";
    if(!record)fail="missing";
    else if(!canonical(enabled)||!canonical(record.enabled))fail="invalid";
    else if(s.last!==null&&time<s.last&&mutant!=="regression")fail="regression";
    else if(time!==record.time)fail="time";
    else if(!same(enabled,record.enabled)&&mutant!=="set")fail="set";
    else if(!enabled.includes(record.selected)&&mutant!=="illegal")fail="illegal";
    if(fail)return {...s,failure:fail};
    return {position:s.position+1,last:time,failure:"",selected:record.selected};
  }
  function oracle(s,r,t,a){
    if(s.failure)return false;
    if(!r||t!==r.time||s.last!==null&&t<s.last)return false;
    const isSortedUnique=x=>x.length>0&&JSON.stringify(x)===JSON.stringify([...new Set(x)].sort((a,b)=>a-b));
    return isSortedUnique(a)&&isSortedUnique(r.enabled)&&JSON.stringify(a)===JSON.stringify(r.enabled)&&a.indexOf(r.selected)>=0;
  }
  let comparisons=0, successes=0, failures=0, sticky=0;
  const detected={reset:0,regression:0,set:0,illegal:0};
  for(const last of [null,0,1])for(const r of [null,...records])for(const t of [0,1])for(const a of sets){
    const s={position:last===null?0:1,last,failure:""};
    const n=step(s,r,t,a),ok=oracle(s,r,t,a);
    comparisons++;
    if(ok){successes++;if(n.failure||n.position!==s.position+1||n.selected!==r.selected)throw Error("accept invariant");}
    else{failures++;if(!n.failure||n.position!==s.position||n.last!==s.last)throw Error("deny invariant");
      const valid={time:1,enabled:[1],selected:1};const retry=step(n,valid,1,[1]);if(retry.failure!==n.failure||retry.position!==n.position)throw Error("sticky invariant");sticky++;
      if(!step(n,valid,1,[1],"reset").failure)detected.reset++;
    }
    for(const m of ["regression","set","illegal"])if(!ok&&!step(s,r,t,a,m).failure)detected[m]++;
  }
  if(Object.values(detected).some(x=>x===0))throw Error("undetected mutant");
  return {scope:"finite abstract choice model, not Rust or actual runtime",comparisons,successes,failures,sticky,detected};
}
console.log(JSON.stringify(checkChoiceModel(), null, 2));
