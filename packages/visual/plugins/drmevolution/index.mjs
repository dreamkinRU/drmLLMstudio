import {evaluateCandidate} from '../../runtime.mjs';
// Adapter only: explicit host readiness, candidate allowlist and verification before commit.
export async function optimize({host,candidates,signal}){
 const outcomes=[];if(!host.ready()||signal?.aborted)return {state:'blocked',outcomes};
 const initial=host.snapshot();let winner=null;
 for(const candidate of candidates.slice(0,4)){
  if(signal?.aborted||!host.ready())return {state:'blocked',outcomes};
  if(!host.allowed(candidate))continue;
  const trial=await host.compare(initial,candidate,signal);
  const score=evaluateCandidate(trial.baseline,trial.candidate);
  const accepted=trial.quality===true&&trial.resources===true&&score.accepted;
  outcomes.push({candidate,...score,accepted});if(accepted&&(!winner||score.gain>winner.gain))winner={candidate,gain:score.gain};
 }
 if(!winner)return {state:'rejected',outcomes};
 if(signal?.aborted||!host.ready()||!host.unchanged(initial))return {state:'blocked',outcomes};
 const verify=await host.compare(initial,winner.candidate,signal);
 if(!verify.quality||!verify.resources||!evaluateCandidate(verify.baseline,verify.candidate).accepted)return {state:'rejected',outcomes};
 if(signal?.aborted||!host.ready()||!host.unchanged(initial))return {state:'blocked',outcomes};
 // Host must implement atomic compare-and-swap; never mutate Core through this adapter.
 return {state:await host.commit(initial,winner.candidate)?'applied':'conflict',outcomes};
}
