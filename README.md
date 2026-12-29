# Mind Dungeon

Markdown notes and hand-drawn maps in one folder. A small, fast desktop program for Windows, written in Rust with [egui](https://github.com/emilk/egui).

![A map with notes, a picture and pen strokes](images/map.png)

A map is a canvas. You draw on it with a pen, drop your notes on it and connect them with arrows. There is no automatic graph: a note is where you put it.

![A note in reading mode](images/note.png)

## What it does

- **Notes** are plain `.md` files with `[[links]]`, `#tags` and front matter. An existing Obsidian folder works.
- **Maps** hold pen strokes with pressure, note cards, text cards, pictures and arrows. An eraser, a selection tool and undo are there too.
- **Text becomes notes:** write a thought on the map and press `N` to turn it into a note.
- **The sidebar follows the map:** it lists the notes of the map you are on, so many small notes stay tidy.
- **Search** in names with `Ctrl+P` and in texts with `Ctrl+Shift+F`.
- **Renaming** a note updates the links and cards that point to it.
- **Changes from outside** are picked up. If a note was changed in two places, both versions are kept.

It has no account, no sync, no plugins, no AI and no telemetry.

## Install

1. Download the `.zip` from the [latest release](https://github.com/seyitbulat/minddungeon-app/releases/latest) and unpack it to a folder of your choice.
2. Start `minddungeon.exe` and choose the folder for your notes. `F1` shows all shortcuts.

The program is not signed yet, so Windows may say that it protected your PC. *More info* and then *Run anyway* starts it. If you would rather not, build it yourself with [Rust](https://rustup.rs) 1.91 or newer:

```powershell
cargo build --release
```

The program is then in `target/release/minddungeon.exe`. To remove Mind Dungeon, delete its folder and `%APPDATA%\Dungeon`. Your notes stay where they are.


- **Language:** English and Turkish, under Settings.
- **Pen:** switch on Windows Ink in the driver of your tablet, otherwise there is no pressure.
- **Other systems:** the program is made for Windows and has not been tried anywhere else.

## Your files

| What | Where |
|---|---|
| Notes | `.md` files, wherever you put them in your folder |
| Maps | `.board` files, JSON with the cards, arrows and strokes |
| Pictures | copied into `Pictures` in the same folder |
| Settings | `%APPDATA%\Dungeon` |

The program changes only what you change. A map that is damaged or was made by a newer version is neither opened nor overwritten.

## Development

```powershell
cargo run                  # start it
./scripts/check.ps1        # format, lint, layer rule and all tests
cargo test --test suite links                    # the tests of one topic
cargo run --release --example bench              # measure speed
cargo run --release --example pen_trial          # see what your pen sends
cargo run --example make_icon                    # after a change of the icon
./scripts/release.ps1      # make the package for download
```

`src/core` holds the logic and knows nothing about the interface. `src/ui` draws it. The tests in `tests/suite` drive the whole program without opening a window.

A few rules keep it that way:

1. `src/core` does not use `egui` or `eframe`. The check script looks for it.
2. Screens do not change documents. They add an `Action`, which is applied at the end of the frame.
3. Only `TextDoc::sync` writes to a file that already exists. Renaming a note is the one exception.
4. Every text the user sees is in `src/core/lang.rs`, in both languages.
5. No `unsafe`, no `unwrap()` in the program. Errors are shown to the user.

Work happens in a private copy, so each release arrives here as one commit. Found a bug? Please open an issue.

## License

[MIT](LICENSE)
