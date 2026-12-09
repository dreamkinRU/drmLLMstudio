// Scoped browser adapter: latest-value queue, explicit flush, no native/GPU claims.
export function createRenderScheduler({request,cancel,apply}){
 const pending=new Map();let ticket=null,closed=false,received=0,coalesced=0,applied=0;
 function drain(){ticket=null;if(closed)return;const batch=[...pending];pending.clear();for(const [id,value] of batch){apply(id,value);applied++}}
 return {push(id,value){if(closed)throw Error('Scheduler disposed');received++;if(pending.has(id))coalesced++;pending.set(id,value);if(ticket===null)ticket=request(drain)},
 flush(){if(ticket!==null)cancel(ticket);drain()},stats(){return {received,coalesced,applied,pending:pending.size}},dispose(){closed=true;if(ticket!==null)cancel(ticket);ticket=null;pending.clear()}};
}
