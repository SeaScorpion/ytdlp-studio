import type { IDockviewHeaderActionsProps } from "dockview-react";
import { Library as LibraryIcon } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState, type PointerEvent } from "react";
import { createPortal } from "react-dom";
import { Guard } from "./Guard";
import { togglePopout } from "./layout";
import { Library } from "./Library";
import { Queue } from "./Queue";
import { saveUi, useStore } from "./store";

const SIZE: Record<string, { width: number; height: number }> = { queue: { width: 540, height: 400 }, library: { width: 800, height: 520 } };
const MIN = { width: 320, height: 180 };

/** A window that hangs from its button. It keeps its size, and only shrinks while the app is too small for it. */
function Anchored({ id, button }: { id: string; button: HTMLElement }) {
  const saved = useStore((s) => s.settings.ui.popoutSizes[id]);
  const [size, setSize] = useState({ width: saved?.width ?? SIZE[id].width, height: saved?.height ?? SIZE[id].height });
  const [at, setAt] = useState({ top: 0, right: 0, room: 0, drop: 0 });
  const grip = useRef<{ x: number; y: number; w: number; h: number; edge: string } | null>(null);
  const ref = useRef<HTMLDivElement>(null);
  const Screen = id === "queue" ? Queue : Library;

  useLayoutEffect(() => {
    const place = () => {
      const r = button.getBoundingClientRect(), floor = document.querySelector(".app .status")?.getBoundingClientRect().top ?? innerHeight;
      const next = { top: Math.round(r.bottom + 4), right: Math.round(innerWidth - r.right), room: Math.round(r.right - 8), drop: Math.round(floor - r.bottom - 12) };
      setAt((o) => (o.top === next.top && o.right === next.right && o.room === next.room && o.drop === next.drop ? o : next));
    };
    place();
    // The button moves when the app is resized, panels are rearranged or the look changes.
    const o = new ResizeObserver(place);
    for (let el: HTMLElement | null = button; el; el = el.parentElement) o.observe(el);
    addEventListener("resize", place);
    return () => { o.disconnect(); removeEventListener("resize", place); };
  }, [button]);

  const width = Math.min(size.width, at.room), height = Math.min(size.height, at.drop);
  const down = (edge: string) => (e: PointerEvent<HTMLElement>) => { e.preventDefault(); e.currentTarget.setPointerCapture(e.pointerId); grip.current = { x: e.clientX, y: e.clientY, w: width, h: height, edge }; };
  const move = (e: PointerEvent) => {
    const g = grip.current;
    if (!g) return;
    setSize((s) => ({
      width: g.edge.includes("w") ? Math.max(MIN.width, Math.min(at.room, g.w + g.x - e.clientX)) : s.width,
      height: g.edge.includes("s") ? Math.max(MIN.height, Math.min(at.drop, g.h + e.clientY - g.y)) : s.height,
    }));
  };
  const up = () => { if (!grip.current) return; grip.current = null; saveUi({ popoutSizes: { ...useStore.getState().settings.ui.popoutSizes, [id]: size } }); };
  if (!at.room) return null;
  return createPortal(<div ref={ref} className="popout" role="region" aria-label={id === "queue" ? "Queue" : "Library"} style={{ top: at.top, right: at.right, width, height }}
    onKeyDown={(e) => { if (e.key === "Escape" && !(e.target as HTMLElement).closest("dialog, input, textarea, select")) { togglePopout(id); button.focus(); } }}>
    <Guard><Screen /></Guard>
    {["w", "s", "sw"].map((edge) => <span key={edge} className={`grip ${edge}`} onPointerDown={down(edge)} onPointerMove={move} onPointerUp={up} onPointerCancel={up} />)}
  </div>, document.querySelector(".app")!);
}

/** Top right of the Pop-out layout. The fill is the current video, the line below it the whole batch. */
export function PopoutButtons({ containerApi, group }: IDockviewHeaderActionsProps) {
  const { settings: { ui }, jobs, batch, paused } = useStore();
  const [here, setHere] = useState(false);
  const [buttons, setButtons] = useState<Record<string, HTMLButtonElement | null>>({});
  useEffect(() => {
    // Only the docked group in the top right corner carries the buttons.
    const f = () => {
      const g = containerApi.groups.filter((g) => g.api.location.type === "grid").map((g) => ({ g, r: g.element.getBoundingClientRect() }));
      g.sort((a, b) => a.r.top - b.r.top || b.r.right - a.r.right);
      setHere(g[0]?.g === group);
    };
    f();
    const d = containerApi.onDidLayoutChange(f);
    return () => d.dispose();
  }, [containerApi, group]);
  const [keep] = useState(() => ({ library: (el: HTMLButtonElement | null) => setButtons((b) => ({ ...b, library: el })), queue: (el: HTMLButtonElement | null) => setButtons((b) => ({ ...b, queue: el })) }));
  if (!ui.popout || !here) return null;
  const live = jobs.filter((j) => j.status === "running"), lanes = live.length ? live : jobs.filter((j) => j.status === "paused" && j.percent > 0).slice(0, 1);
  const total = batch.ids.length, pct = total ? (batch.done / total) * 100 : 0;
  const text = total ? `${batch.done} of ${total} videos done${batch.failed ? `, ${batch.failed} failed` : ""}` : "Nothing downloading";
  const open = ui.popoutOpen, anchor = buttons[open];
  return <div className="popouts">
    <button ref={keep.library} title="Library" aria-label="Library" aria-expanded={open === "library"} onClick={() => togglePopout("library")}><LibraryIcon /></button>
    <button ref={keep.queue} className={`meter ${paused || !live.length ? "still" : ""} ${batch.failed ? "failed" : ""}`} title={`Queue: ${text}`} aria-label={`Queue. ${text}`} aria-expanded={open === "queue"} onClick={() => togglePopout("queue")}>
      <span className="lanes">{lanes.slice(0, 4).map((j) => <i key={j.id}><b style={{ width: `${j.percent}%` }} /></i>)}</span>
      <span className="overall"><b style={{ width: `${pct}%` }} /></span>
    </button>
    {anchor && <Anchored key={open} id={open} button={anchor} />}</div>;
}
