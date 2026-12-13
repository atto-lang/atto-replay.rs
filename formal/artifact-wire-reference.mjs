// Independent experimental framing oracle; not an execution attestation.
function wire(){
 const MAX=1048576, ID=[1n,2n,3n], B=[7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7];
 const eq=(a,b)=>a.length===b.length&&a.every((x,i)=>x===b[i]);
 function compare(a,b){for(let i=0;i<3;i++){if(a[i]<b[i])return -1;if(a[i]>b[i])return 1}return 0}
 function encode(steps,terminal=1,build=B){
  const out=[65,84,82,80,1,...build,terminal];const n=(x,k)=>{x=BigInt(x);for(let i=k-1;i>=0;i--)out.push(Number((x>>BigInt(i*8))&255n))};
  const id=x=>x.forEach(v=>n(v,8));n(steps.length,4);
  for(const s of steps){n(s.time,8);n(s.enabled.length,4);s.enabled.forEach(id);id(s.selected);n(s.events.length,4);for(const ev of s.events)for(const field of ev){n(field.length,4);for(const ch of field)out.push(ch.charCodeAt(0))}}
  return out;
 }
 function decode(raw,expected=B){
  if(raw.length>MAX)throw Error("budget");
  let at=0;function take(n){if(n>raw.length-at)throw Error("truncated");const x=raw.slice(at,at+n);at+=n;return x}
  function num(k){return take(k).reduce((a,b)=>(a<<8n)|BigInt(b),0n)}
  function count(max){const n=Number(num(4));if(n>max)throw Error("budget");return n}
  function id(){return [num(8),num(8),num(8)]}
  if(!eq(take(5),[65,84,82,80,1]))throw Error("magic");
  if(!eq(take(32),expected))throw Error("identity");
  const terminal=take(1)[0];if(terminal>1)throw Error("terminal");
  const steps=[];let last=0n;const n=count(4096);
  for(let i=0;i<n;i++){
    const time=num(8);if(time<last)throw Error("time");last=time;
    const enabled=[];const len=count(4096);for(let j=0;j<len;j++)enabled.push(id());
    const selected=id();
    if(!enabled.length||enabled.some((v,j)=>j>0&&compare(enabled[j-1],v)>=0)||!enabled.some(v=>compare(v,selected)===0))throw Error("choice");
    const events=[];const e=count(4096);
    for(let j=0;j<e;j++){const fields=[];for(let k=0;k<3;k++){const field=take(count(256));if(!field.length||field.some(v=>v<32||v>126))throw Error("field");fields.push(String.fromCharCode(...field))}events.push(fields)}
    steps.push({time,enabled,selected,events});
  }
  if(at!==raw.length)throw Error("trailing");
  return {steps,terminal};
 }
 let roundtrips=0,truncations=0,controls=0;function reject(raw,expected=B){let rejected=false;try{decode(raw,expected)}catch{rejected=true}if(!rejected)throw Error("accepted negative");controls++}
 const fixture=encode([{time:9n,enabled:[ID],selected:ID,events:[["a","assert","failure"]]}]);
 for(let seed=0;seed<512;seed++){
  const steps=[];for(let i=0;i<seed%5;i++){const selected=[1n,2n,BigInt(i)];steps.push({time:BigInt(seed+i),enabled:[selected],selected,events:i%2?[["a","event",String(seed)]]:[]})}
  const raw=encode(steps,seed%2),parsed=decode(raw);if(!eq(raw,encode(parsed.steps,parsed.terminal)))throw Error("roundtrip");
  roundtrips++;
  for(let j=0;j<raw.length;j++){let fail=false;try{decode(raw.slice(0,j))}catch{fail=true}if(!fail)throw Error("prefix accepted");truncations++}
  reject([...raw,0]);reject(raw,[8,...B.slice(1)]);
 }
 for(const [i,v] of [[4,2],[37,2],[38,255],[50,255],[54,255],[85,255],[110,255]]){const raw=fixture.slice();raw[i]=v;reject(raw)}
 reject(encode([{time:0n,enabled:[ID,ID],selected:ID,events:[]}]));
 reject(encode([{time:0n,enabled:[ID],selected:[2n,2n,3n],events:[]}]));
 reject(encode([{time:0n,enabled:[ID],selected:ID,events:[["a","event","\n"]]}]));
 reject(encode([{time:1n,enabled:[ID],selected:ID,events:[]},{time:0n,enabled:[ID],selected:ID,events:[]}]));
 return {scope:"independent host wire reference, not Rust",roundtrips,truncations,controls,fixtureHex:fixture.map(x=>x.toString(16).padStart(2,"0")).join("")}
}
console.log(JSON.stringify(wire(),null,2));
