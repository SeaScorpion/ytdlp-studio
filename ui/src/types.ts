export type Opts = Record<string, string | boolean | string[]>;
export interface Source { kind: string; id: string; title: string; owner: string; url: string }
export interface Item { id: string; url: string; title: string; channel: string; duration: number | null; upload_date: string; approx_date: boolean; thumbnail: string; views: number | null; site: string; index: number | null; count: number | null; source: Source }
export interface Preset { id: string; name: string; media: string; quality: string; container: string; codec: string; audio_format: string; audio_quality: string; subtitles: string; auto_subtitles: boolean; subtitle_langs: string; embed_thumbnail: boolean; write_thumbnail: boolean; embed_metadata: boolean; embed_chapters: boolean; sponsorblock: string; root: string; folder_channel: string; folder_playlist: string; folder_video: string; filename: string; options: Opts; extra_args: string }
export interface Job { id: number; item: Item; preset: Preset; dest: string; status: string; message: string; filepath: string; percent: number; speed: number; eta: number; size: number; phase: string }
export interface Video { id: number; site: string; video_id: string; media: string; title: string; channel: string; source_kind: string; source_title: string; folder: string; filepath: string; size: number; duration: number; upload_date: string; url: string; thumbnail: string; description: string; site_tags: string[]; site_category: string; category: string; tags: string[]; added: number; missing: boolean }
export interface Condition { field: string; op: string; value: string }
export interface Rule { id: string; name: string; enabled: boolean; matching: string; conditions: Condition[]; tags: string[]; category: string }
export interface Schedule { id: string; name: string; enabled: boolean; url: string; preset: string; dest: string; every_hours: number; new_only: boolean; last_run: number; next_run: number; last_result: string }
export interface Tool { name: string; path: string; version: string; source: string }
export interface Opt { flag: string; short: string; metavar: string; description: string; category: string; repeatable: boolean; is_default: boolean; managed: string; risky: boolean }
export interface PluginField { type: string; title?: string; description?: string; default?: any; required?: boolean; sensitive?: boolean }
export interface Plugin { id: string; name: string; version: string; description: string; author: string; command: string; enabled: boolean; tools: string[]; user_config: Record<string, PluginField>; config: Record<string, any>; secrets_saved: string[]; error: string }
export interface Theme { name: string; colors: Record<string, string> }
export interface Ui {
  theme: Theme; themes: Theme[]; font: string; mono: string; size: number; density: "compact" | "normal" | "roomy"; radius: number; gap: number;
  nav: "left" | "right" | "top" | "bottom"; navLabels: boolean; navHidden: string[]; statusBar: boolean; thumbnails: boolean; motion: boolean;
  cssOn: boolean; css: string; layout: any; layouts: { name: string; layout: any; popout?: boolean }[]; popout: boolean; popoutSizes: Record<string, { left: number; top: number; width: number; height: number }>; libraryView: "list" | "grid"; simpleOptions: boolean;
}
export interface Settings {
  root: string; folder_channel: string; folder_playlist: string; folder_video: string; folder_overrides: { name: string; path: string }[]; filename: string; default_preset: string; concurrent: number; gentle: boolean; work_dir: string; rate_limit: string; resume_on_launch: boolean; mixed_link: string; duplicate_check: string;
  cookies: { mode: string; browser: string; profile: string; file: string }; embed_tags: boolean; write_nfo: boolean; use_site_category: boolean; use_site_tags: boolean; categories: string[]; schedules_enabled: boolean; schedule_catchup: boolean; close_to_tray: boolean; minimise_to_tray: boolean; notifications: boolean; clipboard_links: boolean; ignore_config: boolean;
  tools: { ytdlp_path: string; ffmpeg_path: string; deno_path: string; channel: string }; options: Opts; extra_args: string; ui: Ui;
}
