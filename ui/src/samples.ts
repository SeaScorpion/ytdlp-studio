export const FOLDER_FIELDS: [string, string][] = [["Channel", "{channel}"], ["Playlist", "{playlist}"], ["Site", "{site}"], ["Preset", "{preset}"], ["Video or audio", "{type}"], ["Subfolder", "/"]];
export const FILE_FIELDS: [string, string][] = [["Title", "%(title).150B"], ["Video ID", "[%(id)s]"], ["Channel", "%(channel)s"], ["Upload date", "%(upload_date>%Y-%m-%d)s"], ["Playlist number", "%(playlist_index)03d"], ["Playlist name", "%(playlist_title)s"], ["Resolution", "%(height)sp"], ["Length", "%(duration>%H-%M-%S)s"], ["File type", ".%(ext)s"]];
export const folderSample = (v: string) => v.replaceAll("{channel}", "Kiwi Workshop").replaceAll("{playlist}", "Welding basics").replaceAll("{site}", "Youtube").replaceAll("{preset}", "Best quality MP4").replaceAll("{type}", "Video").replaceAll("/", "\\");
const F: Record<string, string> = { title: "Your first weld", id: "a1B2c3D4e5F", channel: "Kiwi Workshop", uploader: "Kiwi Workshop", ext: "mp4", height: "1080", width: "1920", playlist_title: "Welding basics", playlist: "Welding basics", playlist_index: "4", upload_date: "20260314", duration: "754", extractor: "youtube" };
export const fileSample = (v: string) => v.replace(/%\((\w+)(>[^)]*)?\)(0?\d*)?(\.\d+)?[a-zA-Z]/g, (_, k, fmt, w) => {
  if (k === "upload_date" && fmt) return fmt.slice(1).replace("%Y", "2026").replace("%m", "03").replace("%d", "14");
  if (k === "duration" && fmt) return "00-12-34";
  const x = F[k] ?? k; return w?.startsWith("0") ? x.padStart(+w, "0") : x;
}).replaceAll("%%", "%");
