import {useEffect,useRef,useState} from "react";
import {createRoot} from "react-dom/client";
import "./style.css";

type Checkpoint={height:number;verified_notes:number;block_hash:string;commitment_root:string;nullifier_gap_root:string};
type Result={valid:boolean;code:string;height?:number;checkpoints?:Checkpoint[]};
const max=512*1024;
const examples=[
 ['valid','Original bundle'],
 ['tampered-proof','Altered proof'],
 ['tampered-signature','Altered signature'],
 ['wrong-network','Wrong network'],
 ['wrong-height','Wrong height'],
 ['wrong-nullifier-root','Wrong snapshot'],
 ['duplicate-note','Duplicate note'],
] as const;
const explanations:Record<string,string>={
 WRONG_NETWORK:'The bundle does not name the local regtest network.',
 WRONG_POOL:'Only Orchard proofs are accepted in this demo.',
 WRONG_HEIGHT:'The bundle does not match the expected checkpoints, 107 and 109.',
 WRONG_SNAPSHOT:'The block hash or a snapshot root does not match the trusted checkpoint.',
 DUPLICATE_NOTE:'The same Orchard note is listed more than once in a checkpoint.',
 INVALID_SIGNATURE:'The authorization signature does not match the proof and the signed checkpoint.',
 INVALID_PROOF_OR_BACKEND_ERROR:'The Orchard proof did not pass verification against the trusted checkpoint.',
 INVALID_BUNDLE_JSON:'The bundle is not valid JSON in the expected format.',
 WRONG_STATEMENT:'This verifier only accepts ownership and unspentness proofs.',
 WRONG_CHECKPOINT_COUNT:'The bundle must contain both pinned checkpoints.',
 INVALID_NOTE_COUNT:'The checkpoint contains an unsupported number of notes.',
 MALFORMED_NOTE:'A note contains an invalid proof, signature or field encoding.',
 INPUT_TOO_LARGE:'Choose a JSON file under 512 KiB.',
 VERIFIER_BUSY:'The verifier is busy. Try again in a moment.',
 VERIFIER_TIMEOUT:'The verification timed out. Try again.',
 VERIFIER_UNAVAILABLE:'The verification service is unavailable. Try again.',
 LOAD_ERROR:'This example could not be loaded.',
};

function Mark(){return <svg viewBox="0 0 40 40" fill="none" aria-hidden="true"><path d="M20 3 35 11.5V28.5L20 37 5 28.5V11.5L20 3Z" stroke="currentColor" strokeWidth="1.7"/><path d="m11 20 5.7 5.6L29 14" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"/><path d="M20 3v5m15 20.5-4.5-2.6M5 28.5l4.5-2.6" stroke="currentColor" opacity=".6"/></svg>}
function App(){
 const [input,setInput]=useState("");
 const [label,setLabel]=useState("Original bundle");
 const [selected,setSelected]=useState<string>("valid");
 const [result,setResult]=useState<Result|null>(null);
 const [busy,setBusy]=useState(false);
 const [open,setOpen]=useState(false);
 const tick=useRef(0);
 const current=useRef<AbortController|null>(null);
 function next(){
  current.current?.abort();
  current.current=new AbortController();
  return {id:++tick.current,signal:current.current.signal};
 }
 function fault(code:string){setResult({valid:false,code})}
 async function verify(data:string, job=next()){
  if(new TextEncoder().encode(data).length>max){setBusy(false);fault('INPUT_TOO_LARGE');return}
  setBusy(true);setResult(null);
  try{
   const res=await fetch("/api/verify",{method:"POST",headers:{"Content-Type":"application/json"},body:data,signal:job.signal});
   const r:Result=await res.json();
   if(job.id===tick.current)setResult(r);
  }catch{if(job.id===tick.current)fault('VERIFIER_UNAVAILABLE')}
  finally{if(job.id===tick.current)setBusy(false)}
 }
 async function example(id:string,name:string,check=true){
  const job=next();
  setSelected(id);setLabel(name);setResult(null);setBusy(true);
  try{
   const res=await fetch('/api/examples/'+id,{signal:job.signal});
   if(!res.ok)throw Error('example unavailable');
   const data=await res.text();
   if(job.id!==tick.current)return;
   setInput(data);
   if(check){await verify(data,job)}else{setBusy(false)}
  }catch{if(job.id===tick.current){setBusy(false);fault('LOAD_ERROR')}}
 }
 useEffect(()=>{void example('valid','Original bundle',false);return()=>current.current?.abort()},[]);
 async function upload(file?:File){
  if(!file)return;
  const job=next();
  setSelected('');setLabel(file.name);setResult(null);
  setInput('');setBusy(true);
  if(file.size>max){setBusy(false);fault('INPUT_TOO_LARGE');return}
  try{
   const data=await file.text();
   if(job.id===tick.current){setInput(data);await verify(data,job)}
  }catch{if(job.id===tick.current){setBusy(false);fault('INVALID_BUNDLE_JSON')}}
 }
 const good=result?.valid;
 const operationalCodes=new Set(['LOAD_ERROR','VERIFIER_BUSY','VERIFIER_TIMEOUT','VERIFIER_UNAVAILABLE']);
 const headline=busy?'Checking proof bundle…':result?(good?'Proof bundle verified':operationalCodes.has(result.code)?'Verification unavailable':'Proof bundle rejected'):'Ready to verify';
 return <>
  <header className="top"><div className="wrap mast"><div className="brand"><div className="mark"><Mark/></div><div><strong>Zcash Trust</strong><small>PROOF OF FINANCIAL DISCIPLINE</small></div></div><span className="network"><i/>LOCAL REGTEST</span></div></header>
  <main className="wrap">
   <section className="hero"><div className="eyebrow">ORCHARD / HALO2</div><h1>Verify a proof bundle</h1><p>Check that shielded notes were owned and unspent at two checkpoints, without revealing wallet keys or note amounts.</p></section>
   <div className="layout">
    <section className="panel source" aria-labelledby="sourceTitle">
     <div className="panel-title"><span className="step">01</span><h2>Select a bundle</h2></div>
     <div className="filename"><span className="file-icon" aria-hidden="true">{"{ }"}</span><div><strong title={label}>{label}</strong><small>{input?Math.ceil(new TextEncoder().encode(input).length/1024)+' KiB · JSON':'JSON · up to 512 KiB'}</small></div></div>
     <div className="controls"><button className="primary" disabled={!input||busy} onClick={()=>void verify(input)}>Verify bundle <span aria-hidden="true">→</span></button><label className="button upload">Upload JSON<input type="file" accept=".json,application/json" aria-label="Upload JSON" onChange={e=>{void upload(e.currentTarget.files?.[0]);e.currentTarget.value=''}}/></label></div>
     <button className="edit" aria-expanded={open} aria-controls="jsonEditor" onClick={()=>setOpen(!open)}>{open?'Hide JSON editor':'View or edit JSON'} <span aria-hidden="true">{open?'−':'+'}</span></button>
     {open&&<textarea id="jsonEditor" aria-label="Bundle JSON" spellCheck={false} value={input} onChange={e=>{next();setInput(e.target.value);setLabel('Edited JSON');setSelected('');setResult(null);setBusy(false)}}/>}
     <div className="examples"><div className="eyebrow">TRY A TEST CASE</div><div className="chips">{examples.map(([id,name])=><button key={id} data-example={id} aria-pressed={selected===id} onClick={()=>void example(id,name)}>{name}</button>)}</div></div>
    </section>
    <section className="panel result" aria-labelledby="resultTitle">
     <div className="panel-title"><span className="step">02</span><h2 id="resultTitle">Verification result</h2></div>
     <div className={'verdict '+(result?(good?'ok':operationalCodes.has(result.code)?'idle':'bad'):'idle')} role="status" aria-live="polite">
      <span className="verdict-icon" aria-hidden="true">{busy?'…':result?(good?'✓':'!'):'○'}</span><div><strong>{headline}</strong><p>{busy?'The server is checking the pinned roots, proofs and signatures.':result?(good?'Proofs and signatures passed at both checkpoints.':explanations[result.code]??'The bundle was not accepted.'):'Verify the original bundle, upload JSON, or choose a test case.'}</p>
      {result&&!good&&<code>{result.code}{result.height?' · height '+result.height:''}</code>}</div>
     </div>
     <div className="checkpoints">
       {good&&result?.checkpoints?.map(cp=><article key={cp.height} className="checkpoint"><header><strong>Height {cp.height}</strong><span>{cp.verified_notes} verified {cp.verified_notes===1?'note':'notes'}</span></header><details><summary>Block and snapshot roots</summary><dl><dt>Block hash</dt><dd>{cp.block_hash}</dd><dt>Commitment root</dt><dd>{cp.commitment_root}</dd><dt>Nullifier gap root</dt><dd>{cp.nullifier_gap_root}</dd></dl></details></article>)}
       {!good&&<div className="placeholder"><small>TRUSTED CHECKPOINTS</small><p>Height 107 <span aria-hidden="true">→</span> Height 109</p><small>Two separate snapshots. No claim between them.</small></div>}
     </div>
    </section>
   </div>
   <aside className="limits"><div className="eyebrow">WHAT THIS DOES AND DOESN’T PROVE</div><p>Ownership and unspentness at the listed checkpoints on this <strong>local test chain</strong>. It does not establish a minimum balance, continuous balance history, or funds on public Zcash.</p></aside>
  </main>
  <footer className="wrap foot"><span>ZCASH TRUST <span aria-hidden="true">/</span> HACKATHON DEMO</span><a href="/api/examples/valid" download="zcash-trust-bundle.json">Download the public fixture ↓</a></footer>
 </>;
}
createRoot(document.getElementById("root")!).render(<App/>);
