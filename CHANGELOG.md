# Release notes

## 1.3.0

- Pop-out queue and library windows are attached to their buttons. They keep their size when the app is resized, and one is open at a time.
- Settings, library and helper programs now live in your Windows app data folder. They are copied there from the old `data` folder the first time you open this version. The old folder is not changed.
- Your data is backed up before a new version changes its format, and data from a newer version is refused instead of damaged.
- Pausing, clearing the queue and closing the app stop downloads straight away, instead of sometimes taking most of a minute.
- Export and import now include the library's tags and categories.
- New installs save to `Downloads\YTDLP Studio`. Existing download folders stay as they are.

## 1.2.0

- Helper programs close with the app, even after a crash.
- Far less is written to disk, and downloads run one at a time at low priority.
- Right-click menu, a Clear queue button and an optional working folder.

## 1.1.0

- Select videos by upload date, search by field, and the Pop-out layout.

## 1.0.0

- First version.
