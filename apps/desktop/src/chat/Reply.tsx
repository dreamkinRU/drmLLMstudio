import React, { type ReactNode } from "react";
import { presentReply, replyCompletion } from "../chatPresentation";

// Offline, bounded TeX subset. Unknown commands remain visible as source.
function Formula({source,display=false}:{source:string;display?:boolean}){
 const symbols:Record<string,string>={alpha:"α",beta:"β",gamma:"γ",delta:"δ",theta:"θ",lambda:"λ",mu:"μ",pi:"π",sigma:"σ",phi:"φ",omega:"ω",Delta:"Δ",Sigma:"Σ",Omega:"Ω",times:"×",cdot:"·",pm:"±",leq:"≤",geq:"≥",neq:"≠",infty:"∞",sum:"∑",prod:"∏",int:"∫",partial:"∂",rightarrow:"→"};
 let pos=0;
 function atom(depth:number):React.ReactNode {
  if(depth>32||pos>=source.length)throw Error("incomplete formula");
  const ch=source[pos++];
  if(ch==="{"){const children=sequence(depth+1);if(source[pos++]!=="}")throw Error("unclosed group");return <span>{children}</span>;}
  if(ch==="\\"){
   const name=source.slice(pos).match(/^[A-Za-z]+/)?.[0];
   if(!name)return source[pos++]??"\\";
   pos+=name.length;
   if(name==="frac"){const top=atom(depth+1),bottom=atom(depth+1);return <span className="tex-frac"><span>{top}</span><span>{bottom}</span></span>;}
   if(name==="sqrt")return <span className="tex-root">√<span>{atom(depth+1)}</span></span>;
   if(name==="left"||name==="right")return atom(depth+1);
   if(name==="text"||name==="mathrm"||name==="mathbf")return <span style={{fontStyle:"normal",fontWeight:name==="mathbf"?700:400}}>{atom(depth+1)}</span>;
   return symbols[name]??"\\"+name;
  }
  return ch;
 }
 function sequence(depth:number):React.ReactNode[]{
  const out:React.ReactNode[]=[];
  while(pos<source.length&&source[pos]!=="}"){
   const start=pos;
   if(source[pos]==="^"||source[pos]==="_"){const sup=source[pos++]==="^";const child=atom(depth+1);out.push(sup?<sup key={start}>{child}</sup>:<sub key={start}>{child}</sub>);}
   else out.push(<span key={start}>{atom(depth+1)}</span>);
  }
  return out;
 }
 let rendered:React.ReactNode=source;
 try{if(source.length<=8192){rendered=sequence(0);if(pos!==source.length)rendered=source;}}catch{rendered=source;}
 return <span className={display?"tex-formula tex-display":"tex-formula"} title={source}>{rendered}</span>;
}
function MarkdownReply({value}:{value:string}) {
 const inline=(line:string)=>line.split(/(`[^`]+`|\\\([^\n]*?\\\)|(?<!\\)\$(?![\s$])[^$\n]+(?<!\\)\$(?!\d)|\*\*[^*]+\*\*|~~[^~]+~~|\*[^*]+\*)/g).map((part,i)=>part.startsWith("\\(")&&part.endsWith("\\)")?<Formula key={i} source={part.slice(2,-2)}/>:part.startsWith("$")&&part.endsWith("$")&&part.length>2?<Formula key={i} source={part.slice(1,-1)}/>:part.startsWith("**")&&part.endsWith("**")?<strong key={i}>{part.slice(2,-2)}</strong>:part.startsWith("`")&&part.endsWith("`")?<code key={i}>{part.slice(1,-1)}</code>:part.startsWith("~~")&&part.endsWith("~~")?<del key={i}>{part.slice(2,-2)}</del>:part.startsWith("*")&&part.endsWith("*")?<em key={i}>{part.slice(1,-1)}</em>:part);
 const cells=(line:string)=>line.trim().replace(/^\|/,"").replace(/\|$/,"").split(/(?<!\\)\|/).map(x=>x.trim().replace(/\\\|/g,"|"));
 const renderLines=(block:string)=>{
 const lines=block.split("\n");
 const nodes:React.ReactNode[]=[];
 for(let j=0;j<lines.length;j++){
 const line=lines[j];
 if(line.includes("|")&&j+1<lines.length&&cells(lines[j+1]).length===cells(line).length&&cells(lines[j+1]).every(x=>/^:?-{3,}:?$/.test(x))){
 const headers=cells(line),align=cells(lines[++j]).map(x=>x.endsWith(":")?(x.startsWith(":")?"center":"right"):"left") as ("left"|"center"|"right")[];
 const rows:string[][]=[];
 while(j+1<lines.length&&lines[j+1].includes("|")&&cells(lines[j+1]).length===headers.length)rows.push(cells(lines[++j]));
 nodes.push(<div key={j} style={{overflowX:"auto"}}><table style={{borderCollapse:"collapse",width:"100%"}}><thead><tr>{headers.map((x,k)=><th key={k} style={{padding:6,border:"1px solid currentColor",textAlign:align[k]}}>{inline(x)}</th>)}</tr></thead><tbody>{rows.map((row,k)=><tr key={k}>{row.map((x,m)=><td key={m} style={{padding:6,border:"1px solid currentColor",textAlign:align[m]}}>{inline(x)}</td>)}</tr>)}</tbody></table></div>);
 continue;
 }
 if(/^\s*>/.test(line)){nodes.push(<blockquote key={j} style={{borderLeft:"3px solid currentColor",paddingLeft:12,margin:"8px 0",opacity:0.9}}>{inline(line.replace(/^\s*>\s?/,""))}</blockquote>);continue;}
 const heading=line.match(/^#{1,6}\s+(.*)$/);
 const indent=Math.min(8,Math.floor((line.match(/^\s*/)?.[0].replace(/\t/g,"    ").length??0)/2));
 nodes.push(/^\s*\d+\.\s+/.test(line)?<div className="reply-list" style={{paddingInlineStart:12+indent*16}} key={j}>{inline(line.trimStart())}</div>:heading?<h3 key={j}>{inline(heading[1])}</h3>:/^\s*[-*]\s+/.test(line)?<div className="reply-list" style={{paddingInlineStart:12+indent*16}} key={j}>• {inline(line.replace(/^\s*[-*]\s+/,""))}</div>:/^\s*---+\s*$/.test(line)?<hr key={j}/>:line?<div key={j}>{inline(line)}</div>:<div key={j} className="reply-space"/>);
 }
 return nodes;
 };
 return <div className="reply-markdown">{value.split(/(```[\s\S]*?(?:```|$)|(?<!\\)\$\$[\s\S]*?(?:\$\$|$)|\\\[[\s\S]*?(?:\\\]|$))/g).map((block,i)=>block.startsWith("$")&&block.endsWith("$")&&block.length>4?<Formula key={i} display source={block.slice(2,-2)}/>:block.startsWith("\\[")&&block.endsWith("\\]")?<Formula key={i} display source={block.slice(2,-2)}/>:block.startsWith("```")?<pre key={i}><code>{block.replace(/^```[^\n]*\n?/,"").replace(/```$/,"")}</code></pre>:<div key={i}>{renderLines(block)}</div>)}</div>;
}
export function Reply({raw,streaming=false,state,finishReason}:{raw:string;streaming?:boolean;state?:string|null;finishReason?:string}){
 const {answer,reasoning}=presentReply(raw,streaming);
 const notice=streaming?null:replyCompletion(raw,state,finishReason).notice;
 return <>{reasoning&&<details className="chat-reasoning"><summary>Размышления модели</summary><p>{reasoning}</p></details>}{answer?<MarkdownReply value={answer}/>:streaming?<p className="muted">{reasoning?"Модель размышляет…":"Обработка запроса…"}</p> :!reasoning&&!notice?<p className="muted">Ответ отсутствует</p>:null}{notice&&<p className="chat-error">{notice}</p>}</>;
}
