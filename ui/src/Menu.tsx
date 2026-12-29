import { useLayoutEffect, useRef, type MouseEvent, type ReactNode } from "react";
import { create } from "zustand";

export interface MenuItem { label: string; icon?: ReactNode; run: () => void }
const useMenu = create<{ x: number; y: number; items: MenuItem[] }>(() => ({ x: 0, y: 0, items: [] }));
const close = () => useMenu.setState({ items: [] });

/** Shows a right-click menu. The Menu key and Shift+F10 open it too. */
export function openMenu(e: MouseEvent, items: MenuItem[]) {
  e.preventDefault();
  const r = e.currentTarget.getBoundingClientRect();
  // The keyboard gives no position, so open beside the item itself.
  const keys = e.clientX === 0 && e.clientY === 0;
  useMenu.setState({ x: keys ? r.left + 24 : e.clientX, y: keys ? r.top + 24 : e.clientY, items });
}

export function Menu() {
  const { x, y, items } = useMenu();
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const back = document.activeElement as HTMLElement | null, r = el.getBoundingClientRect();
    el.style.left = `${Math.max(4, Math.min(x, innerWidth - r.width - 4))}px`;
    el.style.top = `${Math.max(4, Math.min(y, innerHeight - r.height - 4))}px`;
    el.querySelector("button")?.focus({ preventScroll: true });
    const away = (e: Event) => { if (!el.contains(e.target as Node)) close(); };
    addEventListener("pointerdown", away, true); addEventListener("wheel", away, true); addEventListener("blur", close); addEventListener("resize", close);
    return () => {
      removeEventListener("pointerdown", away, true); removeEventListener("wheel", away, true); removeEventListener("blur", close); removeEventListener("resize", close);
      if (!document.activeElement || document.activeElement === document.body) back?.focus?.({ preventScroll: true });
    };
  }, [x, y, items]);
  if (!items.length) return null;
  const move = (by: number) => { const b = [...ref.current!.querySelectorAll("button")]; b[(b.indexOf(document.activeElement as HTMLButtonElement) + by + b.length) % b.length].focus(); };
  return <div ref={ref} className="menu" role="menu" onContextMenu={(e) => e.preventDefault()} onKeyDown={(e) => {
    if (e.key === "ArrowDown") move(1); else if (e.key === "ArrowUp") move(-1); else if (e.key === "Escape" || e.key === "Tab") close(); else return;
    e.preventDefault(); e.stopPropagation();
  }}>{items.map((i) => <button key={i.label} role="menuitem" tabIndex={-1} onClick={() => { close(); i.run(); }}>{i.icon}{i.label}</button>)}</div>;
}
