# YTDLP Studio

A Windows app for [yt-dlp](https://github.com/yt-dlp/yt-dlp), built with Rust and Tauri. Paste a video, playlist or channel link, choose which videos you want, and download them.

| | |
|---|---|
| Version | 1.3.0 ([release notes](CHANGELOG.md)) |
| Platform | Windows 10 and 11, 64-bit |
| Language | Rust with Tauri; the interface is React and TypeScript. An approved change from the usual C# and WPF |
| App ID | `nz.seascorpion.ytdlpstudio` |
| Data | `%LOCALAPPDATA%\nz.seascorpion.ytdlpstudio\data` |
| Tracker | [Bugs and requests](https://claude.ai/artifact/GgbLV7X51PL7oPDoWYBLpn) (private) |

## Get it

1. Download the zip from the [latest release](https://github.com/SeaScorpion/ytdlp-studio/releases/latest).
2. Unzip it anywhere you like.
3. Run `YTDLP-Studio.exe`. It is not code-signed, so Windows may show a SmartScreen warning.
4. Select **Install all** to fetch yt-dlp, ffmpeg and Deno from their official GitHub releases.

The app needs Microsoft's WebView2, which is included with Windows 11 and current Windows 10.

To update, close the app and replace `YTDLP-Studio.exe`. Your data is kept separately. When updating from 1.2 or older, put the new `.exe` where the old one was, so it can find your data.

## Where things go

```text
Downloads\YTDLP Studio        or the folder you chose
├── Channels\<channel name>
├── Playlists\<playlist name>
└── Videos

%LOCALAPPDATA%\nz.seascorpion.ytdlpstudio\data
├── settings.json and others  settings, presets, rules, schedules
├── library.db                library, tags and queue
├── bin, plugins              helper programs and plugins
└── backups                   made before a new version changes the format
```

To move to another computer, use **Settings, Backup**.

Change any of this in **Settings, Folders and filenames**. Each preset can also have its own folders.

## Good to know

- **Duplicates:** a video is skipped when a file with its ID is already in the destination folder. Keep `[%(id)s]` in the filename for this to work after renaming or moving files.
- **Search:** `title: weld, channel: kiwi` searches single fields, `-shorts` or `-title: live` leaves things out, and quotes keep a phrase together. `category:` and `tag:` work in the Library.
- **By date:** ticks videos uploaded on or before, on or after, or between dates. YouTube lists dates as "3 years ago", so videos too close to your date stay unticked until you choose **Check exact dates**.
- **Pop-out layout:** in **Appearance**, opens the queue and library from buttons at the top right. Drag a window's left or bottom edge to resize it. The queue button shows the current video, with the whole batch on the line below.
- **Layout:** drag tabs to move, split or stack screens. Save arrangements in **Appearance**.
- **Custom CSS:** if it makes the app unusable, press Ctrl+Shift+0 to turn it off.
- **Schedules:** only run while the app is open, and are off by default.
- **Unfinished files:** wait in a `.unfinished` folder beside the finished ones, or in a working folder you choose, and go when a download finishes or leaves the queue.
- **Easy on your computer:** downloads run one at a time and at low priority. Change both in **Settings, Downloads**.
- **Pausing:** stops yt-dlp and continues from the partial file, where the site allows it.
- **YouTube stopped working?** Update yt-dlp in **Settings, Tools** first.

## Jellyfin and Emby

Each video gets its category as the *genre* and your tags as *keywords*, inside the file. Media servers read tags more reliably from NFO files, so one is written beside each video too. Add the download folder as a **Movies** library with NFO metadata turned on.

## Plugins

Plugins are [MCP](https://modelcontextprotocol.io) servers, so they can be written in any language. AI tagging is planned as one. See [docs/PLUGINS.md](docs/PLUGINS.md).

## Build it yourself

Needs Rust, Node 22 and Microsoft's C++ Build Tools.

```powershell
cd ui; npm ci; npm run build; cd ..
cargo build --release -p ytdlp-studio --features custom-protocol
```

| Folder | Contents |
|---|---|
| `crates/core` | The engine: queue, folders, tags, schedules, plugins. No window code |
| `src-tauri` | The window and tray icon |
| `ui` | The interface, in React and TypeScript |

`cargo test -p studio-core` runs the tests. To work on the interface in a browser, run `cargo run -p studio-core --example devserver -- <data folder> <download folder>` and `npm run dev` in `ui`.

### Publish a new version

Change `version` in `Cargo.toml` and `src-tauri/tauri.conf.json`, add the version to `CHANGELOG.md` and the table above, run `cargo check -p studio-core` to update `Cargo.lock`, commit and push. Then on GitHub open **Releases**, choose **Draft a new release**, create a matching tag such as `v1.0.1` on `main`, and publish it.

GitHub builds and tests the app, then adds the download to that release about 12 minutes later. Pushing the tag with git works too.
