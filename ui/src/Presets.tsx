import { Copy, Download, Plus, Star, Trash2, Upload } from "lucide-react";
import { useEffect, useState } from "react";
import { pickSave } from "./bridge";
import { importBackup } from "./Backup";
import { Button, PathField, PatternField, Select, Text, Toggle, uid } from "./kit";
import { OptionsEditor } from "./Options";
import { FILE_FIELDS, fileSample, FOLDER_FIELDS, folderSample } from "./samples";
import { run, savePresets, saveSettings, toast, useStore } from "./store";
import type { Preset } from "./types";

const BLANK: Omit<Preset, "id"> = { name: "New preset", media: "video", quality: "best", container: "mp4", codec: "any", audio_format: "mp3", audio_quality: "0", subtitles: "none", auto_subtitles: false, subtitle_langs: "en.*", embed_thumbnail: true, write_thumbnail: false, embed_metadata: true, embed_chapters: true, sponsorblock: "off", root: "", folder_channel: "", folder_playlist: "", folder_video: "", filename: "", options: {}, extra_args: "" };

export function Presets() {
  const { presets, settings, editPreset } = useStore();
  const [tab, setTab] = useState("simple"), [cmd, setCmd] = useState("");
  const p = presets.find((x) => x.id === editPreset) ?? presets.find((x) => x.id === settings.default_preset) ?? presets[0];
  const choose = (id: string) => useStore.setState({ editPreset: id });
  const put = (c: Partial<Preset>) => savePresets(presets.map((x) => (x.id === p.id ? { ...x, ...c } : x)));
  const add = (x: Omit<Preset, "id">) => { const id = uid(); savePresets([...presets, { ...x, id }]); choose(id); };
  useEffect(() => { const t = setTimeout(async () => setCmd((await run<string>("preview", { preset: p })) ?? ""), 250); return () => clearTimeout(t); }, [p, settings]);
  const exportOne = async () => { const path = await pickSave("Export preset", `${p.name.replace(/[^\w -]/g, "")}.json`, "json"); if (path && (await run("file.write", { path, text: JSON.stringify({ app: "ytdlp-studio", presets: [p] }, null, 2) })) !== undefined) toast("success", "Preset exported"); };
  const video = p.media !== "audio";

  return <div className="panel split">
    <nav className="side" aria-label="Presets">
      <div className="row"><Button icon={<Plus />} onClick={() => add(BLANK)}>New</Button><Button kind="quiet" title="Import presets" icon={<Upload />} onClick={importBackup} /></div>
      {presets.map((x) => <button key={x.id} className={`side-item ${x.id === p.id ? "on" : ""}`} aria-current={x.id === p.id} onClick={() => choose(x.id)}><span className="clip grow">{x.name}</span>{x.id === settings.default_preset && <Star aria-label="Default" />}</button>)}
    </nav>
    <div className="scroll grow" key={p.id + tab}><div className="page">
      <div className="row"><input className="title-input grow" aria-label="Preset name" value={p.name} onChange={(e) => put({ name: e.target.value })} />
        <Button kind="quiet" icon={<Star />} disabled={p.id === settings.default_preset} onClick={() => saveSettings({ default_preset: p.id })}>{p.id === settings.default_preset ? "Default" : "Make default"}</Button>
        <Button kind="quiet" title="Duplicate" icon={<Copy />} onClick={() => add({ ...p, name: `${p.name} copy` })} /><Button kind="quiet" title="Export" icon={<Download />} onClick={exportOne} />
        <Button kind="quiet" title="Delete" icon={<Trash2 />} disabled={presets.length === 1} onClick={() => { const old = presets; savePresets(presets.filter((x) => x.id !== p.id)); if (p.id === settings.default_preset) saveSettings({ default_preset: presets.find((x) => x.id !== p.id)!.id }); toast("info", `Deleted ${p.name}`, { label: "Undo", run: () => savePresets(old) }); }} /></div>
      <code className="command">{cmd}</code>
      <div className="tabs" role="tablist">{[["simple", "Simple"], ["folders", "Folders and filename"], ["advanced", `Advanced${Object.keys(p.options).length ? ` (${Object.keys(p.options).length})` : ""}`]].map(([v, l]) => <button key={v} role="tab" aria-selected={tab === v} onClick={() => setTab(v)}>{l}</button>)}</div>
      {tab === "simple" && <>
        <section>
          <Select label="Download" value={p.media} onChange={(media) => put({ media })} options={[["video", "Video"], ["audio", "Audio only"]]} />
          {video ? <>
            <Select label="Quality" value={p.quality} onChange={(quality) => put({ quality })} options={[["best", "Best available"], ["2160", "Up to 4K (2160p)"], ["1440", "Up to 1440p"], ["1080", "Up to 1080p"], ["720", "Up to 720p"], ["480", "Up to 480p"], ["360", "Up to 360p"]]} />
            <Select label="File type" value={p.container} onChange={(container) => put({ container })} options={[["mp4", "MP4"], ["mkv", "MKV"], ["webm", "WebM"], ["any", "Whatever the site provides"]]} help={p.container === "webm" ? "WebM cannot hold cover art, and only accepts some video formats." : undefined} />
            <Select label="Preferred codec" value={p.codec} onChange={(codec) => put({ codec })} options={[["any", "No preference"], ["h264", "H.264, plays almost anywhere"], ["h265", "H.265"], ["vp9", "VP9"], ["av01", "AV1, smallest files"]]} help="Resolution comes first, then this choice." />
          </> : <>
            <Select label="Format" value={p.audio_format} onChange={(audio_format) => put({ audio_format })} options={[["best", "Original, no conversion"], ["mp3", "MP3"], ["m4a", "M4A"], ["opus", "Opus"], ["vorbis", "Ogg Vorbis"], ["flac", "FLAC"], ["wav", "WAV"], ["aac", "AAC"], ["alac", "ALAC"]]} />
            <Select label="Bitrate" value={p.audio_quality} onChange={(audio_quality) => put({ audio_quality })} options={[["0", "Best variable"], ["320K", "320 kbps"], ["256K", "256 kbps"], ["192K", "192 kbps"], ["128K", "128 kbps"]]} help="Only used when converting." />
          </>}
        </section>
        {video && <section><h2>Subtitles</h2>
          <Select label="Subtitles" value={p.subtitles} onChange={(subtitles) => put({ subtitles })} options={[["none", "Do not download"], ["embed", "Inside the video"], ["file", "As separate files"], ["both", "Both"]]} />
          {p.subtitles !== "none" && <><Text label="Languages" value={p.subtitle_langs} onChange={(subtitle_langs) => put({ subtitle_langs })} help='Codes separated by commas, such as "en.*,mi". Use "all" for every language.' mono /><Toggle label="Include automatic captions" value={p.auto_subtitles} onChange={(auto_subtitles) => put({ auto_subtitles })} /></>}</section>}
        <section><h2>Extras</h2>
          <Toggle label="Cover art inside the file" value={p.embed_thumbnail} onChange={(embed_thumbnail) => put({ embed_thumbnail })} />
          <Toggle label="Cover image beside the file" help="Media servers can use it as a poster." value={p.write_thumbnail} onChange={(write_thumbnail) => put({ write_thumbnail })} />
          <Toggle label="Title, channel and description inside the file" value={p.embed_metadata} onChange={(embed_metadata) => put({ embed_metadata })} />
          <Toggle label="Chapters" value={p.embed_chapters} onChange={(embed_chapters) => put({ embed_chapters })} />
          <Select label="Sponsored sections" value={p.sponsorblock} onChange={(sponsorblock) => put({ sponsorblock })} options={[["off", "Leave as they are"], ["mark", "Mark as chapters"], ["remove", "Cut out"]]} help="Uses the community SponsorBlock database, YouTube only." /></section>
      </>}
      {tab === "folders" && <section>
        <p className="help">Leave a box empty to use the app-wide setting.</p>
        <PathField label="Download folder" value={p.root} placeholder={settings.root} onChange={(root) => put({ root })} />
        <PatternField label="Channel folder" value={p.folder_channel} placeholder={settings.folder_channel} onChange={(folder_channel) => put({ folder_channel })} fields={FOLDER_FIELDS} sample={folderSample} />
        <PatternField label="Playlist folder" value={p.folder_playlist} placeholder={settings.folder_playlist} onChange={(folder_playlist) => put({ folder_playlist })} fields={FOLDER_FIELDS} sample={folderSample} />
        <PatternField label="Single video folder" value={p.folder_video} placeholder={settings.folder_video} onChange={(folder_video) => put({ folder_video })} fields={FOLDER_FIELDS} sample={folderSample} />
        <PatternField label="Filename" value={p.filename} placeholder={settings.filename} onChange={(filename) => put({ filename })} fields={FILE_FIELDS} sample={fileSample} />
      </section>}
      {tab === "advanced" && <><Text wide mono label="Extra arguments" value={p.extra_args} onChange={(extra_args) => put({ extra_args })} help="Added to the end of the command, exactly as you would type them." /><OptionsEditor key={p.id} value={p.options} onChange={(options) => put({ options })} /></>}
    </div></div>
  </div>;
}
