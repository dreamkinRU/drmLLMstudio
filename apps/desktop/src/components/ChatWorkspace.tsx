import type { ReactNode } from "react";
export function ChatWorkspace({main,resources}:{main:ReactNode;resources:ReactNode}){
 return <div className="chat-workspace"><div className="chat-main">{main}</div><aside className="chat-resources">{resources}</aside></div>;
}
