import { FolderOpen, Plus, X } from "lucide-react";
import { exportAll, importBackup } from "./Backup";
import { Button, Num, PathField, PatternField, Select, Text, Toggle } from "./kit";
import { OptionsEditor } from "./Options";
import { FILE_FIELDS, fileSample, FOLDER_FIELDS, folderSample } from "./samples";
import { run, saveSettings as put, useStore } from "./store";
import { ToolSettings } from "./Tools";

const TABS = [["downloads", "Downloads"], ["folders", "Folders and filenames"], ["tags", "Tags and media servers"], ["cookies", "Cookies"], ["window", "Window and tray"], ["tools", "Tools"], ["options", "All yt-dlp options"], ["backup", "Backup"]];

export function Settings() {
  const { settings: s, presets, dataDir, version, settingsTab: tab } = useStore();
  const go = (settingsTab: string) => useStore.setState({ settingsTab });
  const c = s.cookies, cookies = (p: object) => put({ cookies: { ...c, ...p } });
  const over = s.folder_overrides;
  return <div className="panel split">
    <nav className="side" aria-label="Settings">{TABS.map(([v, l]) => <button key={v} className={`side-item ${tab === v ? "on" : ""}`} aria-current={tab === v} onClick={() => go(v)}>{l}</button>)}</nav>
    <div className="scroll grow" key={tab}><div className="page"><h1>{TABS.find((t) => t[0] === tab)![1]}</h1>
      {tab === "downloads" && <>
        <section>
          <Select label="Default preset" value={s.default_preset} onChange={(default_preset) => put({ default_preset })} options={presets.map((p) => [p.id, p.name])} />
          <Num label="Downloads at once" value={s.concurrent} min={1} max={16} onChange={(concurrent) => put({ concurrent: Math.round(concurrent) })} help="One is easiest on your disk. Many at once can also get you blocked by a site." />
          <Text label="Speed limit" value={s.rate_limit} onChange={(rate_limit) => put({ rate_limit })} placeholder="No limit" help='For each download, such as "500K" or "2M" per second.' />
          <Toggle label="Give way to other programs" help="Downloads and conversions run at low priority, so the computer stays responsive. They may take a little longer when it is busy." value={s.gentle} onChange={(gentle) => put({ gentle })} />
          <Toggle label="Continue the queue when the app opens" value={s.resume_on_launch} onChange={(resume_on_launch) => put({ resume_on_launch })} />
        </section>
        <section><h2>Links and duplicates</h2>
          <Select label="Video inside a playlist" value={s.mixed_link} onChange={(mixed_link) => put({ mixed_link })} options={[["ask", "Ask me"], ["video", "Download just the video"], ["playlist", "List the whole playlist"]]} />
          <Select label="Skip videos I already have" value={s.duplicate_check} onChange={(duplicate_check) => put({ duplicate_check })} options={[["folder", "In the folder being saved to"], ["root", "Anywhere in the download folder"], ["off", "Never skip"]]} help="Matched by video ID, so renamed files count as long as the ID stays in the name. Video and audio copies are separate." />
          <Toggle label="Offer links I copy" help="Looks at the clipboard only when you switch back to this window." value={s.clipboard_links} onChange={(clipboard_links) => put({ clipboard_links })} />
        </section></>}
      {tab === "folders" && <>
        <section><PathField label="Download folder" value={s.root} onChange={(root) => put({ root })} />
          <PatternField label="Channel links" value={s.folder_channel} onChange={(folder_channel) => put({ folder_channel })} fields={FOLDER_FIELDS} sample={folderSample} />
          <PatternField label="Playlist links" value={s.folder_playlist} onChange={(folder_playlist) => put({ folder_playlist })} fields={FOLDER_FIELDS} sample={folderSample} />
          <PatternField label="Single videos" value={s.folder_video} onChange={(folder_video) => put({ folder_video })} fields={FOLDER_FIELDS} sample={folderSample} /></section>
        <section><PathField label="Working folder" value={s.work_dir} onChange={(work_dir) => put({ work_dir })} placeholder="Beside the finished files" help="Where unfinished files are kept. On another drive, each finished file is copied across once." /></section>
        <section><PatternField label="Filename" value={s.filename} onChange={(filename) => put({ filename })} fields={FILE_FIELDS} sample={fileSample} />
          {!s.filename.includes("[%(id)s]") && <p className="help warn">Keep [%(id)s] in the name so renamed or moved videos are still recognised as downloaded.</p>}
          {!s.filename.includes("%(ext)s") && <p className="help warn">Add .%(ext)s at the end, or files will have no type.</p>}</section>
        <section><h2>Special folders</h2><p className="help">Always save a particular channel or playlist somewhere else.</p>
          {over.map((o, i) => <div className="row" key={i}><input aria-label="Channel or playlist name" placeholder="Exact channel or playlist name" value={o.name} onChange={(e) => put({ folder_overrides: over.map((x, k) => (k === i ? { ...x, name: e.target.value } : x)) })} /><input className="grow mono" aria-label="Folder" placeholder="Full folder path" value={o.path} onChange={(e) => put({ folder_overrides: over.map((x, k) => (k === i ? { ...x, path: e.target.value } : x)) })} /><Button kind="quiet" title="Remove" icon={<X />} onClick={() => put({ folder_overrides: over.filter((_, k) => k !== i) })} /></div>)}
          <Button icon={<Plus />} onClick={() => put({ folder_overrides: [...over, { name: "", path: "" }] })}>Add folder</Button></section></>}
      {tab === "tags" && <section>
        <Toggle label="Write tags and category into files" help="Category is stored as genre. Tags are stored as keywords in videos and as grouping in audio." value={s.embed_tags} onChange={(embed_tags) => put({ embed_tags })} />
        <Toggle label="Write an NFO file beside each video" help="Jellyfin and Emby read tags most reliably from these. Use a Movies library with NFO reading turned on." value={s.write_nfo} onChange={(write_nfo) => put({ write_nfo })} />
        <Toggle label="Use the site's category when no rule sets one" value={s.use_site_category} onChange={(use_site_category) => put({ use_site_category })} />
        <Toggle label="Also add the creator's own tags" help="These are often long and messy." value={s.use_site_tags} onChange={(use_site_tags) => put({ use_site_tags })} /></section>}
      {tab === "cookies" && <section><p className="help">Cookies let yt-dlp see videos your account can see, such as private or age-restricted ones. Sites may limit accounts that download heavily, so only turn this on when you need it.</p>
        <Select label="Cookies" value={c.mode} onChange={(mode) => cookies({ mode })} options={[["none", "Do not use"], ["browser", "Read from a browser"], ["file", "Use a cookies.txt file"]]} />
        {c.mode === "browser" && <><Select label="Browser" value={c.browser} onChange={(browser) => cookies({ browser })} options={["firefox", "chrome", "edge", "brave", "opera", "vivaldi", "chromium", "whale"].map((b) => [b, b[0].toUpperCase() + b.slice(1)])} help={c.browser === "firefox" ? undefined : "Chrome-based browsers often block this on Windows. Firefox or a cookies.txt file is more reliable."} /><Text label="Profile" value={c.profile} onChange={(profile) => cookies({ profile })} placeholder="Most recently used" /></>}
        {c.mode === "file" && <PathField what="file" label="File" value={c.file} onChange={(file) => cookies({ file })} help="Anyone with this file can use your account, so keep it private." />}</section>}
      {tab === "window" && <section>
        <Toggle label="Close to tray" help="The close button hides the window and downloads keep going. Use Quit in the tray menu to exit." value={s.close_to_tray} onChange={(close_to_tray) => put({ close_to_tray })} />
        <Toggle label="Minimise to tray" value={s.minimise_to_tray} onChange={(minimise_to_tray) => put({ minimise_to_tray })} />
        <Toggle label="Notify me when downloads finish" help="Only when the window is in the background." value={s.notifications} onChange={(notifications) => put({ notifications })} /></section>}
      {tab === "tools" && <><ToolSettings /><section><Toggle label="Ignore yt-dlp config files" help="Keeps downloads predictable by using only what you set in this app." value={s.ignore_config} onChange={(ignore_config) => put({ ignore_config })} /></section></>}
      {tab === "options" && <><p className="help">Applied to every download. Presets can override these.</p><Text wide mono label="Extra arguments" value={s.extra_args} onChange={(extra_args) => put({ extra_args })} /><OptionsEditor value={s.options} onChange={(options) => put({ options })} /></>}
      {tab === "backup" && <><section><p className="help">Settings, presets, rules, schedules, theme, layout and your library's tags in one file. Videos themselves are not included. It includes folder paths and scheduled links, but not cookies themselves or plugin secrets.</p><div className="row"><Button onClick={exportAll}>Export settings</Button><Button onClick={importBackup}>Import settings</Button></div></section>
        <section><h2>App folder</h2><p className="mono clip">{dataDir}</p><Button icon={<FolderOpen />} onClick={() => run("open.data")}>Open folder</Button><p className="muted">YTDLP Studio {version}</p></section></>}
    </div></div>
  </div>;
}
