import React, { useState } from "react";
import type { ReactNode } from "react";

export function CollapsibleSection({ id, title, action, children, testId, className, defaultOpen = true }: {
  id: string;
  title: string;
  action?: ReactNode;
  children: ReactNode;
  testId?: string;
  className?: string;
  defaultOpen?: boolean;
}) {
  const [open, setOpen] = useState(defaultOpen);
  return <section className={`panel collapsible-section ${className ?? ""}`} aria-label={title} data-testid={testId} data-open={open}>
    <div className="section-title">
      <h2>{title}</h2>
      <div className="button-row">
        {action}
        <button type="button" aria-expanded={open} aria-controls={id} onClick={() => setOpen(value => !value)}>{open ? "Свернуть" : "Развернуть"}</button>
      </div>
    </div>
    {open && <div className="panel-body" id={id}>{children}</div>}
  </section>;
}
