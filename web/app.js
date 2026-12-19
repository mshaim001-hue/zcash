'use strict';
const form=document.querySelector('#claim'), result=document.querySelector('#result');
const txid=document.querySelector('#txid'), height=document.querySelector('#height');
const buttons=[...form.querySelectorAll('button')];
let active=false;
function show(kind,title,message,rows=[]) {
  result.className='panel '+kind;
  const h=document.createElement('h2'); h.textContent=title;
  const p=document.createElement('p'); p.textContent=message;
  result.replaceChildren(h,p);
  if(rows.length){
    const dl=document.createElement('dl');dl.className='rows';
    for(const [k,v] of rows){const dt=document.createElement('dt'),dd=document.createElement('dd');dt.textContent=k;dd.textContent=v;dl.append(dt,dd);}
    result.append(dl);
  }
}
async function demo(wrong) {
  if(active)return;
  try{
    const r=await fetch('/api/demo',{cache:'no-store'});
    if(!r.ok) throw Error();
    const d=await r.json();txid.value=d.txid;height.value=d.expected_height+(wrong?1:0);
    form.requestSubmit();
  }catch{show('','Example unavailable','Could not load the public demo transaction.');}
}
document.querySelector('#demo').addEventListener('click',()=>demo(false));
document.querySelector('#wrong').addEventListener('click',()=>demo(true));
form.addEventListener('submit',async e=>{
  e.preventDefault();if(active)return;active=true;
  buttons.forEach(b=>b.disabled=true);
  show('','Verifying live…','Checking both Testnet endpoints and the local proof. The first run also initializes the verifying key.');
  try{
    const r=await fetch('/api/verify',{method:'POST',headers:{'Content-Type':'application/json'},cache:'no-store',
      body:JSON.stringify({txid:txid.value.trim(),expected_height:Number(height.value)})});
    let d;try{d=await r.json();}catch{throw Error();}
    if(r.ok&&d.status==='verified'){
      show('verified','Verified','Native Ironwood Halo2 proof verified locally.',[
        ['Network / block',d.network+' / '+d.height.toLocaleString('en-US')],
        ['Ironwood actions',String(d.ironwood_actions)],['Chain evidence',d.nodes.join(' + ')],
        ['Block hash',d.block_hash]
      ]);
    }else if(d.status==='rejected'){show('rejected','Rejected',d.detail);}
    else{show('','Inconclusive',d.detail||'The service could not finish. No verification was claimed.');}
  }catch{show('','Inconclusive','The service could not finish. No verification was claimed.');}
  finally{active=false;buttons.forEach(b=>b.disabled=false);}
});
