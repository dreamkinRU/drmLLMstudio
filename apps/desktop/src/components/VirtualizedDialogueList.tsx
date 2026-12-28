import React, { useState } from "react";
import type { HistoryRecord } from "../../../../packages/contracts/enums.generated";

export const DIALOGUE_ROW_HEIGHT = 48;
const VIEWPORT_HEIGHT = 320;
const OVERSCAN = 4;

export function VirtualizedDialogueList({ entries, onSelect }: {
  entries: readonly HistoryRecord[];
  onSelect: (entry: HistoryRecord) => void;
}) {
  const [scrollTop, setScrollTop] = useState(0);
  const viewportHeight = Math.min(VIEWPORT_HEIGHT, Math.max(DIALOGUE_ROW_HEIGHT, entries.length * DIALOGUE_ROW_HEIGHT));
  const maxScroll = Math.max(0, entries.length * DIALOGUE_ROW_HEIGHT - viewportHeight);
  const effectiveScroll = Math.min(scrollTop, maxScroll);
  const start = Math.max(0, Math.floor(effectiveScroll / DIALOGUE_ROW_HEIGHT) - OVERSCAN);
  const end = Math.min(entries.length, Math.ceil((effectiveScroll + viewportHeight) / DIALOGUE_ROW_HEIGHT) + OVERSCAN);
  return <div className="virtual-dialogue-list" role="list" aria-label={`Диалоги: ${entries.length} записей`}
    data-dialogue-total={entries.length} style={{ height: viewportHeight }}
    onScroll={event => setScrollTop(event.currentTarget.scrollTop)}>
    <div className="virtual-dialogue-spacer" style={{ height: entries.length * DIALOGUE_ROW_HEIGHT }}>
      {entries.slice(start, end).map((entry, offset) => {
        const index = start + offset;
        return <div className="virtual-dialogue-row" role="listitem" key={entry.generationId}
          style={{ transform: `translateY(${index * DIALOGUE_ROW_HEIGHT}px)` }}>
          <button type="button" title={entry.prompt} onClick={() => onSelect(entry)}>{entry.prompt.slice(0, 120)}</button>
          <small>{entry.state}</small>
        </div>;
      })}
    </div>
  </div>;
}
