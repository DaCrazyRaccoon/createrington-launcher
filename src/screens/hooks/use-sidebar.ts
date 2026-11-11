import { useState } from "react";

export interface SidebarState {
  collapsed: boolean;
  toggle: () => void;
}

const STORAGE_KEY = "sidebar-collapsed";
const NARROW_WINDOW_PX = 1000;

function wasCollapsed(): boolean | null {
  try {
    const value = localStorage.getItem(STORAGE_KEY);
    return value === null ? null : value === "true";
  } catch {
    return null;
  }
}

function store(collapsed: boolean) {
  try {
    localStorage.setItem(STORAGE_KEY, String(collapsed));
  } catch {
    return;
  }
}

export function useSidebar(): SidebarState {
  const [collapsed, setCollapsed] = useState(
    () => wasCollapsed() ?? window.innerWidth < NARROW_WINDOW_PX,
  );

  return {
    collapsed,
    toggle() {
      store(!collapsed);
      setCollapsed(!collapsed);
    },
  };
}
