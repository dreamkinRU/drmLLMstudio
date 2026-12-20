import React, { type ReactNode } from "react";

export function Panel({title,action,children,id}:{title:string;action?:ReactNode;children:ReactNode;id:string}) {
  return <section className="panel" data-audit={id}><div className="section-title"><h2>{title}</h2>{action}</div><div className="panel-body">{children}</div></section>;
}
export function Metric({name,value,detail,progress}:{name:string;value:ReactNode;detail:string;progress?:number|null}) {
  return <article className="metric" data-audit={name}><span className="metric-label">{name}</span><strong>{value}</strong><small>{detail}</small>{progress!=null&&<progress value={progress} max={100} aria-label={name}/>}</article>;
}
