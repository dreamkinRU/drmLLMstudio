import {normalize} from './backends.js';
let canvas:OffscreenCanvas|undefined;
const scope=globalThis as unknown as {onmessage:(e:MessageEvent)=>void;postMessage:(v:unknown)=>void};
scope.onmessage=e=>{const m=e.data;if(m.type==='init'){canvas=m.canvas;return;}if(m.type!=='draw')return;try{if(!canvas)throw Error('Canvas not initialized');if(canvas.width!==m.w)canvas.width=m.w;if(canvas.height!==m.h)canvas.height=m.h;const ctx=canvas.getContext('2d');if(!ctx)throw Error('No 2D context');ctx.clearRect(0,0,m.w,m.h);ctx.strokeStyle=m.color;ctx.lineWidth=2;ctx.beginPath();normalize(m.points,m.w,m.h).forEach((p,i)=>i?ctx.lineTo(p.x,p.y):ctx.moveTo(p.x,p.y));ctx.stroke();scope.postMessage({id:m.id});}catch(err){scope.postMessage({id:m.id,error:String(err)});}};
