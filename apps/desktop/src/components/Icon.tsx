import React from "react";

// Unified vector icon set (stroke, 24x24, currentColor). No emoji glyphs.
const paths: Record<string, React.ReactNode> = {
  chat: <><path d="M4 5h16v11H9l-5 4V5z" /><path d="M8 9h8M8 12h5" /></>,
  overview: <><rect x="4" y="4" width="7" height="7" rx="1" /><rect x="13" y="4" width="7" height="7" rx="1" /><rect x="4" y="13" width="7" height="7" rx="1" /><rect x="13" y="13" width="7" height="7" rx="1" /></>,
  obs: <><path d="M3 12h4l3-7 4 14 3-7h4" /></>,
  console: <><rect x="3" y="4" width="18" height="16" rx="2" /><path d="M7 9l3 3-3 3M12 15h5" /></>,
  agents: <><rect x="5" y="8" width="14" height="10" rx="2" /><path d="M12 8V5M9 13h.01M15 13h.01M9 16h6" /><circle cx="12" cy="3.5" r="1.5" /></>,
  providers: <><path d="M12 3l8 4.5v9L12 21l-8-4.5v-9L12 3z" /><path d="M12 12l8-4.5M12 12v9M12 12L4 7.5" /></>,
  models: <><path d="M12 3l8 4.5v9L12 21l-8-4.5v-9L12 3z" /><path d="M12 8v8M8 10l8 4M16 10l-8 4" /></>,
  files: <><path d="M6 3h8l4 4v14H6V3z" /><path d="M14 3v4h4M9 12h6M9 16h6" /></>,
  patches: <><path d="M14.5 4.5l5 5L8 21H3v-5L14.5 4.5z" /><path d="M12.5 6.5l5 5" /></>,
  code: <><path d="M8 6l-5 6 5 6M16 6l5 6-5 6M13 4l-2 16" /></>,
  tasks: <><path d="M4 6l2 2 3-3M4 13l2 2 3-3M4 20l2 2 3-3" /><path d="M12 6h8M12 13h8M12 20h8" /></>,
  plugins: <><path d="M10 4h4v3a2 2 0 1 0 4 0V4h2v6h-3a2 2 0 1 0 0 4h3v6h-6v-3a2 2 0 1 0-4 0v3H4v-6h3a2 2 0 1 0 0-4H4V4h6z" transform="scale(0.9) translate(1.3,1.3)" /></>,
  skills: <><path d="M12 3l2.7 5.6 6.1.8-4.5 4.2 1.1 6-5.4-3-5.4 3 1.1-6L3.2 9.4l6.1-.8L12 3z" /></>,
  repositories: <><circle cx="6" cy="6" r="2.5" /><circle cx="6" cy="18" r="2.5" /><circle cx="18" cy="8" r="2.5" /><path d="M6 8.5v7M18 10.5c0 4-5 4-9.5 4.5" /></>,
  markdown: <><rect x="3" y="4" width="18" height="16" rx="2" /><path d="M7 15l3-6 3 6M8.2 12.5h3.6M15 9v6M15 15l2-2M15 15l-2-2" /></>,
  roadmap: <><path d="M9 4L4 6v14l5-2 6 2 5-2V4l-5 2-6-2z" /><path d="M9 4v14M15 6v14" /></>,
  voice: <><rect x="9" y="3" width="6" height="11" rx="3" /><path d="M5 11a7 7 0 0 0 14 0M12 18v3" /></>,
  mcp: <><path d="M9 3v4M15 3v4M6 7h12v4a6 6 0 0 1-12 0V7z" /><path d="M12 17v4" /></>,
  screen: <><rect x="3" y="4" width="18" height="12" rx="2" /><path d="M9 20h6M12 16v4" /></>,
  auto: <><path d="M13 2L4 14h6l-1 8 9-12h-6l1-8z" /></>,
  router: <><rect x="3" y="14" width="18" height="7" rx="2" /><path d="M7 14v-4h10v4M12 10V6M8 6h8" /><circle cx="7.5" cy="17.5" r=".8" /><circle cx="12" cy="17.5" r=".8" /></>,
  routing: <><circle cx="5" cy="19" r="2" /><circle cx="19" cy="5" r="2" /><path d="M7 17c6 0 4-10 10-10" /></>,
  vibe: <><path d="M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8L12 3z" /><path d="M19 15l.9 2.6L22.5 18l-2.6.9L19 21.5l-.9-2.6L15.5 18l2.6-.9L19 15z" /></>,
  sandbox: <><path d="M3 8l9-5 9 5v8l-9 5-9-5V8z" /><path d="M3 8l9 5 9-5M12 13v8" /></>,
  palette: <><path d="M12 3a9 9 0 1 0 0 18c1.5 0 2-1 1.5-2-.6-1.2.2-2.5 1.5-2.5H17a4 4 0 0 0 4-4c0-5-4-9.5-9-9.5z" /><circle cx="7.5" cy="11" r="1" /><circle cx="10" cy="7.5" r="1" /><circle cx="14.5" cy="7" r="1" /></>,
  diagnostics: <><path d="M3 12h4l3-7 4 14 3-7h4" /><circle cx="12" cy="12" r="9" opacity=".35" /></>,
  settings: <><circle cx="12" cy="12" r="3" /><path d="M19 12a7 7 0 0 0-.1-1.2l2-1.5-2-3.4-2.3.9a7 7 0 0 0-2-1.2L14.2 3h-4l-.4 2.6a7 7 0 0 0-2 1.2l-2.3-.9-2 3.4 2 1.5a7 7 0 0 0 0 2.4l-2 1.5 2 3.4 2.3-.9a7 7 0 0 0 2 1.2l.4 2.6h4l.4-2.6a7 7 0 0 0 2-1.2l2.3.9 2-3.4-2-1.5c.07-.4.1-.8.1-1.2z" /></>,
  update: <><path d="M12 3v10M8 9l4 4 4-4" /><path d="M4 17v2a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2" /></>,
  resources: <><rect x="4" y="4" width="16" height="16" rx="2" /><path d="M4 10h16M10 10v10" /></>,
  gauge: <><path d="M4 14a8 8 0 1 1 16 0" /><path d="M12 14l4-5" /><path d="M4 18h16" /></>,
  layout: <><rect x="3" y="4" width="18" height="16" rx="2" /><path d="M3 9h18M9 9v11" /></>,
  audit: <><circle cx="12" cy="12" r="9" /><path d="M8 12.5l2.5 2.5L16 9.5" /></>,
  user: <><circle cx="12" cy="8" r="4" /><path d="M4 21c1.5-4 5-5.5 8-5.5s6.5 1.5 8 5.5" /></>,
  bot: <><rect x="5" y="8" width="14" height="11" rx="2" /><path d="M12 8V4M9 13h.01M15 13h.01M9.5 16.5h5" /><circle cx="12" cy="3" r="1" /></>,
  send: <><path d="M3 11l18-8-8 18-2.5-7.5L3 11z" /></>,
  stop: <><rect x="6" y="6" width="12" height="12" rx="1.5" /></>,
  copy: <><rect x="9" y="9" width="11" height="11" rx="2" /><path d="M5 15V5a1 1 0 0 1 1-1h10" /></>,
  thermometer: <><path d="M10 4a2 2 0 0 1 4 0v9.5a4.5 4.5 0 1 1-4 0V4z" /><circle cx="12" cy="17" r="1.6" /></>,
  chart: <><path d="M4 20V4M4 20h16" /><path d="M7 15l4-5 3 3 5-7" /></>,
  search: <><circle cx="10.5" cy="10.5" r="6.5" /><path d="M15.5 15.5L21 21" /></>,
  bell: <><path d="M6 9a6 6 0 0 1 12 0c0 5 2 6 2 6H4s2-1 2-6" /><path d="M10 19a2 2 0 0 0 4 0" /></>,
  chevronLeft: <path d="M14 6l-6 6 6 6" />,
  chevronRight: <path d="M10 6l6 6-6 6" />,
  chevronDown: <path d="M6 10l6 6 6-6" />,
  menu: <path d="M4 7h16M4 12h16M4 17h16" />,
};

export type IconName = keyof typeof paths;
export function Icon({ name, size = 18, className, strokeWidth = 1.7 }: { name: IconName; size?: number; className?: string; strokeWidth?: number }) {
  return (
    <svg className={"icon" + (className ? " " + className : "")} width={size} height={size} viewBox="0 0 24 24"
      fill="none" stroke="currentColor" strokeWidth={strokeWidth} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" focusable="false">
      {paths[name]}
    </svg>
  );
}
