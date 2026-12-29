import React, { useState } from "react";
import { Icon, type IconName } from "./Icon";

export type NavItem = {
  id: string;
  label: string;
  /** Accessible name kept compatible with existing browser tests (legacy glyph prefix). */
  compatName: string;
  icon: IconName;
  run?: () => void;
  current?: boolean;
  disabled?: boolean;
  /** Declared in the navigation registry but not implemented in this release. Never faked. */
  future?: boolean;
};
export type NavGroup = { id: string; label: string; items: NavItem[] };

function NavButton({ item, collapsed }: { item: NavItem; collapsed: boolean }) {
  const future = item.future === true;
  return (
    <button
      type="button"
      className={future ? "nav-future" : undefined}
      aria-current={item.current ? "page" : undefined}
      aria-label={item.compatName}
      aria-disabled={future || item.disabled ? true : undefined}
      disabled={future || item.disabled}
      data-tip={item.label}
      data-future={future ? "true" : undefined}
      data-nav={item.id}
      title={future ? `${item.label} — не реализовано в текущем релизе` : item.label}
      onClick={item.run}
    >
      <Icon name={item.icon} size={18} />
      <span className="nav-label">{item.label}{future && <em className="future-chip">скоро</em>}</span>
      {!collapsed && future && <span className="sr-only">не реализовано</span>}
    </button>
  );
}

export function NavRail({ groups, collapsed, onToggleCollapsed }: {
  groups: NavGroup[];
  collapsed: boolean;
  onToggleCollapsed: () => void;
}) {
  const [openGroups, setOpenGroups] = useState<Record<string, boolean>>(() => {
    const initial: Record<string, boolean> = {};
    for (const group of groups) initial[group.id] = group.items.some(item => item.current);
    return initial;
  });
  const toggleGroup = (id: string) => setOpenGroups(prev => ({ ...prev, [id]: !prev[id] }));
  return (
    <aside className={"sidebar" + (collapsed ? " rail-collapsed" : " rail-expanded")} aria-label="Навигация" data-testid="nav-rail" data-collapsed={collapsed}>
      <div className="rail-head">
        <button type="button" className="rail-toggle" onClick={onToggleCollapsed}
          aria-expanded={!collapsed} aria-label={collapsed ? "Развернуть панель навигации" : "Свернуть панель навигации"}
          data-tip={collapsed ? "Развернуть" : "Свернуть"} title={collapsed ? "Развернуть панель навигации" : "Свернуть панель навигации"}>
          <Icon name={collapsed ? "chevronRight" : "chevronLeft"} size={16} />
          <span className="nav-label">Свернуть</span>
        </button>
      </div>
      <nav aria-label="Разделы приложения">
        {groups.map(group => {
          const open = openGroups[group.id] !== false;
          if (collapsed) {
            return <React.Fragment key={group.id}>{group.items.map(item => <NavButton key={item.id} item={item} collapsed />)}</React.Fragment>;
          }
          return (
            <section className="rail-group" key={group.id} data-group={group.id}>
              <button type="button" className="rail-group-head" aria-expanded={open} data-group-head={group.id} onClick={() => toggleGroup(group.id)}>
                <span className="nav-label">{group.label}</span>
                <Icon name="chevronDown" size={13} className={open ? "rot-open" : ""} />
              </button>
              {open && group.items.map(item => <NavButton key={item.id} item={item} collapsed={false} />)}
            </section>
          );
        })}
      </nav>
    </aside>
  );
}
