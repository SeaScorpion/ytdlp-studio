import { Copy, Plus, Trash2, X } from "lucide-react";
import { Button, Tags, Toggle, uid } from "./kit";
import { run, saveRules, saveSettings, toast, useStore } from "./store";
import type { Rule } from "./types";

const FIELDS = [["title", "Title"], ["description", "Description"], ["channel", "Channel"], ["playlist", "Playlist"], ["site", "Site"], ["site_tags", "Creator's tags"], ["site_category", "Site category"], ["duration", "Length in minutes"], ["media", "Type (video or audio)"]];
const TEXT = [["contains", "contains"], ["not_contains", "does not contain"], ["equals", "is"], ["regex", "matches pattern"]], NUM = [["gt", "is more than"], ["lt", "is less than"]];

export function Rules() {
  const { rules, videos, settings } = useStore();
  const known = [...new Set(videos.flatMap((v) => v.tags).concat(rules.flatMap((r) => r.tags)))].sort();
  const edit = (id: string, p: Partial<Rule>) => saveRules(rules.map((r) => (r.id === id ? { ...r, ...p } : r)));
  const add = () => saveRules([...rules, { id: uid(), name: `Rule ${rules.length + 1}`, enabled: true, matching: "all", conditions: [{ field: "title", op: "contains", value: "" }], tags: [], category: "" }]);
  return <div className="panel scroll"><div className="page">
    <header className="page-head"><div><h1>Tag rules</h1><p className="muted">Rules run on each finished download. Tags add up; the first matching category wins.</p></div>
      <div className="row"><Button disabled={!rules.length || !videos.length} onClick={async () => { const n = await run<number>("rules.apply"); if (n === 0) toast("info", "No rules changed anything"); }}>Apply to whole library</Button><Button kind="main" icon={<Plus />} onClick={add}>Add rule</Button></div></header>
    <section><h2>Categories</h2><p className="help">Your own list. It appears as suggestions, and future plugins choose from it.</p><Tags label="Categories" value={settings.categories} onChange={(categories) => saveSettings({ categories })} placeholder="Add category" /></section>
    {!rules.length && <div className="empty"><p>No rules yet. For example: when the title contains "tutorial", add the tag "Tutorial" and set the category to "Learning".</p></div>}
    {rules.map((r) => <section key={r.id} className={`rule ${r.enabled ? "" : "dim"}`}>
      <div className="row"><input className="title-input grow" aria-label="Rule name" value={r.name} onChange={(e) => edit(r.id, { name: e.target.value })} /><Toggle label="On" value={r.enabled} onChange={(enabled) => edit(r.id, { enabled })} />
        <Button kind="quiet" title="Duplicate rule" icon={<Copy />} onClick={() => saveRules([...rules, { ...r, id: uid(), name: `${r.name} copy` }])} /><Button kind="quiet" title="Delete rule" icon={<Trash2 />} onClick={() => { const old = rules; saveRules(rules.filter((x) => x.id !== r.id)); toast("info", `Deleted ${r.name}`, { label: "Undo", run: () => saveRules(old) }); }} /></div>
      <div className="row">When <select aria-label="Match" value={r.matching} onChange={(e) => edit(r.id, { matching: e.target.value })}><option value="all">all of these are true</option><option value="any">any of these is true</option></select></div>
      {r.conditions.map((c, i) => { const num = c.field === "duration"; const put = (p: object) => edit(r.id, { conditions: r.conditions.map((x, k) => (k === i ? { ...x, ...p } : x)) }); return <div className="row cond" key={i}>
        <select aria-label="Field" value={c.field} onChange={(e) => put({ field: e.target.value, op: (e.target.value === "duration") !== num ? (num ? "contains" : "gt") : c.op })}>{FIELDS.map(([v, l]) => <option key={v} value={v}>{l}</option>)}</select>
        <select aria-label="Test" value={c.op} onChange={(e) => put({ op: e.target.value })}>{(num ? NUM : TEXT).map(([v, l]) => <option key={v} value={v}>{l}</option>)}</select>
        <input className="grow" aria-label="Value" type={num ? "number" : "text"} value={c.value} placeholder={c.op.includes("contains") ? "Separate words with commas to match any" : ""} onChange={(e) => put({ value: e.target.value })} />
        <Button kind="quiet" title="Remove condition" icon={<X />} disabled={r.conditions.length === 1} onClick={() => edit(r.id, { conditions: r.conditions.filter((_, k) => k !== i) })} /></div>; })}
      <Button kind="quiet" icon={<Plus />} onClick={() => edit(r.id, { conditions: [...r.conditions, { field: "title", op: "contains", value: "" }] })}>Add condition</Button>
      <div className="row wrap then"><span>Add tags</span><Tags label="Tags to add" value={r.tags} onChange={(tags) => edit(r.id, { tags })} known={known} /><label className="inline">Category <input list="rule-cats" value={r.category} placeholder="Leave as is" onChange={(e) => edit(r.id, { category: e.target.value })} /></label></div>
    </section>)}
    <datalist id="rule-cats">{settings.categories.map((c) => <option key={c} value={c} />)}</datalist>
  </div></div>;
}
