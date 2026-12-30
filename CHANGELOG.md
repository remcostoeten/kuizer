# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). The release workflow puts the section that matches the tagged version on the GitHub release.

For each release, record the uncompressed sizes of `kuizer` and `kuizer-gui` for `x86_64-unknown-linux-gnu`. Measure the packaged executables in decimal MB (1 MB = 1,000,000 bytes).

## [Unreleased]

## [0.3.12] - 2026-12-30

### Changed

- The desktop app has a new look: near-black surfaces, one sans typeface (Geist) instead of the serif titles and monospace figures, the main view set in a panel beside the sidebar, an overview with a ring chart and a disk meter, and a failed cleanup reported in a bar under the list instead of a dialog.
- A running cleanup shows a progress bar under the list with the items done, the space freed, the time taken and a Cancel button (Esc). Cancelling also stops the emptying of the trash partway.
- `appearance.accent` has a new default, `neutral` (white in the dark theme). Set it to `orange` for the old color.
- Large files, old downloads and disk explorer entries follow `delete.mode` like every other source: deleted for good by default, moved to the trash only with `delete.mode = "trash"` or "Move to the trash" in the desktop app settings. They used to go to the trash whatever the setting said.

### Fixed

- After a cleanup moves items to the trash, the desktop app measures the trash again, so the Trash section and its sidebar size grow right away instead of after the next scan.
- Emptying the trash removes symlinks too, without touching what they point to. One link used to stay behind and mark the whole trash as not deleted.
- The desktop app no longer says "Nothing was deleted" when part of a cleanup failed, and it measures the trash again after a failed emptying.

### Sizes

- The packaged `kuizer` binary is 7.23 MB and `kuizer-gui` is 21.31 MB. In 0.3.11 they were 7.23 MB and 21.43 MB.

## [0.3.11] - 2026-12-18

### Added

- `kuizer usage --remove PATH` moves a folder or file to the trash after a preview, like the disk explorer in the desktop app. It works only inside the measured folders and refuses protected paths. `--dry-run` previews and `-y` skips the question.
- The terminal UI has a disk tab on `9`: browse the measured disk by size with `enter` and `h`, and move a folder or file to the trash with `d`. It follows `scan.whole_disk` and opens at the scanned folder. `disk.open` and `disk.up` rebind its keys.

### Changed

- `kuizer usage` measures the whole disk that holds the given folders, like the desktop app, so its totals add up to what the disk uses. The tree opens the way down to each given folder, marked `[measured]`, and shows `--depth` levels below it. `--no-whole-disk` or `scan.whole_disk = false` measures only the given folders. The JSON report lists the given folders as `scanned`.

## [0.3.10] - 2026-12-18

### Changed

- The disk explorer in the desktop app measures the whole disk that holds the scanned folders, so its totals add up to what the disk uses. The scanned folder is one level inside it. Removing still works only inside the scanned folders. `scan.whole_disk = false`, the start screen or the settings turn it off.
- The overview's disk bar shows used space no scan can see as "hidden": folders only an administrator may open, deleted files apps still hold open and filesystem overhead.

### Added

- Folders kuizer may not open are marked "needs root" in the disk explorer and `[needs root]` in `kuizer usage`, and folders that hold them say how many. `kuizer usage --json` reports this as `locked` on each node.
- The packaged `kuizer` binary is 7.11 MB and `kuizer-gui` is 21.43 MB. In 0.3.9 they were 7.10 MB and 21.41 MB.

## [0.3.9] - 2026-12-13

### Added

- A broom mascot in the desktop app. It stands on the start screen, sweeps while a scan runs and smiles in an empty list. `appearance.mascot = false` hides it, also in the settings. With `appearance.motion = false` it stands still.

### Changed

- kuizer has a new logo, the same broom. The app icons, the tray icons and the macOS install window use it.
- Confirming the removal of `review` items no longer asks for the item count to be typed, in the desktop app, the terminal UI and the CLI. They still always ask, also with `delete.confirm = false`.
- `kuizer big --clean --yes` moves the selected files to the trash without a prompt. It used to refuse unless `--count N` gave the exact number, which still works.
- The packaged `kuizer` binary is 7.10 MB and `kuizer-gui` is 21.41 MB. In 0.3.8 they were 7.11 MB and 19.48 MB.

### Fixed

- The macOS app icon was blurry at its largest size, because the bundle enlarged a 512 pixel image to 1024.

## [0.3.8] - 2026-12-13

### Added

- A pacman repository for Arch Linux on x86_64. After adding it to `/etc/pacman.conf`, `pacman -Syu kuizer` installs and updates the prebuilt CLI and desktop app. Every release updates it.
- `appearance.window_controls` is `auto` (default), `always` or `never`, also in the settings. `always` shows the minimize, maximize and close buttons of the desktop app when a window manager is set up without title bars, and makes the title bar drag the window there.

### Changed

- The desktop app starts faster on Linux. It no longer opens every installed font before the first window, only the ones needed for characters its own fonts lack. With 3,431 fonts that are not in memory yet, the first frame came after 0.36 instead of 2.16 seconds. The first start after the update still reads them all.
- The desktop app shows where each result comes from. The overview splits the reclaimable space into what is in the scanned folders and what is elsewhere on the computer, every section names the folders it covers, and the start screen separates options for the chosen folder from options for the whole computer.

### Fixed

- The minimize button in the desktop app's title bar had no visible icon.

## [0.3.7] - 2026-12-12

### Added

- `appearance.accent` has a fifth color, `orange`, also in the settings.

### Changed

- The desktop app has a new design: warm black surfaces with hairline borders, light serif titles, monospace figures and an orange accent. The titlebar spans the window, every section has a bar with its title and actions, the selection bar is docked under the list, and the settings open as a page instead of a dialog.
- The overview shows what can be reclaimed on a disk scale, the biggest safe wins, the sections by size, the largest folders and the space removed per month. The breakdowns of project artifacts follow below.
- The disk explorer shows the treemap next to the folder list. The Open, Reveal and Trash buttons in each row are gone; the keys and the item menu do the same.
- `appearance.accent` defaults to `orange` and `appearance.density` to `compact`. A config that sets either key keeps its value.
- Motion in the desktop app: toasts rise in and sink out, the selection bar slides out of the bottom edge and the toast above it moves along, buttons and sidebar items recolor while pressed, and a row toggled twice in quick succession continues from where it was. A frame of the toast, a confirmation or the selection bar no longer redraws the list behind it.
- The desktop app bundles Figtree, JetBrains Mono and Newsreader instead of Schibsted Grotesk.

### Fixed

- The desktop app's lists could not be reached with Tab. The list is now a Tab stop after its filters with a visible focus ring, and opening a section from the sidebar or leaving the filter field with the keyboard moves to its list.

### Security

- Updated `serde_json` to a version without RUSTSEC-2026-0649, RUSTSEC-2026-0650 and RUSTSEC-2026-0659.

### Removed

- The `kuizer` AUR package, which compiled kuizer from source and took minutes. Releases publish only `kuizer-bin`, which installs the prebuilt binaries and provides `kuizer`.

## [0.3.6] - 2026-12-06

### Added

- The desktop app's Issues view shows the root-owned files warning from `kuizer doctor`.

### Changed

- A removal that fails because root owns the item no longer says to use sudo and to allow administrator rights in one message. It points only at the setting.

### Fixed

- The desktop app's diagnostics panel read the mount table, disk space and tool paths on every redraw. It now collects them off the UI thread, once per scan or settings change.

## [0.3.5] - 2026-12-06

### Added

- The history keeps the items a cleanup could not remove, with the reason. `kuizer history` has a FAILED column, `kuizer history show` lists them, and the TUI and the desktop app show a failed count per cleanup, with the reasons in the desktop app's tooltip. A cleanup where every removal failed is recorded too.
- `kuizer doctor` warns about items kuizer could not delete that are owned by root. When they sit in a project with a Docker Compose file, it suggests setting `user:` on the service so new files stay yours.

### Fixed

- A desktop app test deleted through the real history file on every test run. It now runs in its isolated home like the other deletion tests.

## [0.3.4] - 2026-12-06

### Fixed

- Emptying the trash also clears `Trash/expunged`, where KDE leaves items it could not delete. On the machine this was found on, 1.7 GB had piled up there.
- `delete.elevate` now also covers the trash, so root-owned items in it are removed as administrator.
- A removal that fails for lack of rights says how to allow administrator rights when they are off.

## [0.3.3] - 2026-12-06

### Changed

- Scans no longer push the rest of the system out of memory on Linux. kuizer keeps the kernel cache a scan builds up (file names, inodes, file data) within `scan.cache_limit`, 512 MB by default, on top of its own memory, through its own systemd scope. A home scan that left 2 GB of cache and stalled other apps now leaves about 300 MB and finished in 3.2 s instead of 8.6 s. `0` turns it off.

## [0.3.2] - 2026-12-04

### Added

- `delete.elevate` (off by default): items your user cannot remove are removed as administrator after one password prompt per cleanup, through `sudo` in a terminal or `pkexec` in the desktop app and the TUI. The administrator process checks every item against the same guard, and those items are deleted for good. The desktop app has the switch under Settings, Deleting.
- The desktop app can stop a running cleanup with Esc or the Stop button in the "Deleting" notice (`delete.stop`). Items already being removed finish; the rest stay in place.
- The TUI stops a running scan with `S` (`scan.stop`) and keeps what it found so far, and stops a running cleanup with `D` (`delete.stop`): items not yet started stay selected.
- The TUI key help, the desktop app's settings and its keyboard shortcuts panel show the kuizer version.

## [0.3.1] - 2026-12-03

### Added

- Flatpak bundles of the CLI and the desktop app for x86_64 and aarch64 on every release.
- The release workflow points the `kuizer` and `kuizer-bin` AUR packages at the new version and pushes them to the AUR.

### Changed

- Arch Linux installation instructions now recommend `yay -S kuizer-bin` for the prebuilt CLI and desktop app.

- The macOS `.dmg` opens a branded install window with the app and an Applications shortcut.
- New social images and tray icons for Linux and macOS.

## [0.3.0] - 2026-12-01

### Added

- **Diagnostics (`kuizer doctor` / `kuizer diagnostics` and GUI Diagnostics panel)**: Fast, zero-subprocess system and scan diagnostics covering per-mount disk health and SSD/HDD storage detection, configuration & safety checks, trash and privilege tool availability, issue breakdowns, and live walk telemetry (folders/sec, files/sec, hardlinks deduplicated, symlinks skipped). Supports `kuizer doctor [PATH]...`, `--scan`, `--json`, and `--quiet` in the CLI, and renders a live Diagnostics panel at the top of the **Issues** view in the desktop app.
- **Large folder discovery (`large-folder`)**: `kuizer big --folders` and the desktop app's **Large files** section now surface heavy folders composed of smaller files alongside large single files and old downloads — skipping wrapper folders dominated by already-reported subfolders or files. Heavy folders are tagged `Folder` with a dedicated **Folders** filter chip in the GUI, re-measured safely before removal, and always move to the trash as `review` items via the core delete guard.
- **Opt-in developer mode (`[developer]` config)**: `kuizer` now acts as a general computer cleaner out of the box (`developer.enabled = false` by default). Enabling `[developer]` (or toggling **Developer items** on the start screen or in **Settings → Scanning**) unlocks granular toggles for `artifacts`, `caches`, `toolchains`, `docker`, and `repos`. `kuizer big --include-artifacts` opts into scanning inside project artifact directories even when developer mode is enabled.
- **GUI Scanning settings & general-mode Overview**: Added persistent **Developer items**, **Old downloads**, and **Unknown app caches** toggles under **Settings → Scanning**. In general mode, the sidebar and keyboard tab cycling hide developer sections, the Overview highlights **Largest folders**, and the scan footer displays single-pass walk throughput.

### Performance

- **Single-pass unified scan engine**: Rebuilt the disk-usage walker with a work-stealing directory queue, per-directory inode sorting prior to `stat_at`, a 64-shard hardlink deduplication table, and a lock-free leaf-directory fast path. `usage::measure_report` now computes the disk usage tree, large files, large folders, and walk diagnostics in a **single filesystem walk** (~1.6× faster standalone `usage`, ~3.4× faster combined `usage + big`, and ~4.3× faster general-mode GUI scans by eliminating redundant walks).
- **Concurrent Downloads inspection**: `kuizer big` now scans old downloads in `~/Downloads` in parallel with the main large-items walk.

### Changed

- App and browser caches remain enabled by default in general mode, while developer package caches (`npm`, `cargo`, `pip`, etc.) follow `[developer].caches` in GUI/general scans.
- `docs/config.example.toml` documents the new `[developer]` section and all six keys.

### Fixed

- Emptying a Freedesktop trash folder now keeps the `.trashinfo` metadata file for any item that could not be removed (such as skipped symlinks), so it remains restorable.
- Recursive deletion now reports the foreign owner with a `sudo` hint when `PermissionDenied` occurs on a file or parent directory owned by another user.

## [0.2.0] - 2026-11-29

- kuizer is now a general PC cleaner that also deeply cleans developer artifacts, caches, toolchains, Docker and duplicates, and the package descriptions say so.
- CLI: `kuizer usage` (`du`) shows which folders and files use the disk as a tree with sizes, shares and `[protected]` labels, with `--depth`, `--limit`, `--min-size`, `--all-filesystems`, `--apparent` and `--json`. It deletes nothing, and `docs/report.schema.json` describes its report.
- GUI: a Disk Explorer section draws disk usage as a treemap.
- CLI: `kuizer system clean` runs each package tool's own cleanup after a preview, with `sudo` in a terminal or `pkexec` in a graphical session (`system.escalate`). `system.journal_keep` and `system.pacman_keep` set what stays. The desktop app cleans the same items through `pkexec`.
- GUI: the Overview is general-first, with a disk usage bar and the biggest safe wins across sources. `Shift+1` to `Shift+9` now open Overview, Disk Explorer, App caches, Trash, System, Large files, Project artifacts, Developer caches and Toolchains.
- GUI: Large files can be filtered by kind: Video, Archive, Disk image, Installer, AI model, Audio and Other.
- Large files: `big.min_size` now defaults to `250MB` and `big.limit` to `200`.
- Catalog: new entries `android-avd-config`, `electron-builder-cache`, `cypress-cache`, `debuginfod-cache`, `chrome-headless-cache`, `dotslash-cache`, `codex-runtimes`, `telegram-cache-macos` and `homebrew-logs`. Flatpak app caches are listed per app as `flatpak:<app-id>` with the app's name, and `--select flatpak-app-caches` still matches all of them.
- GUI: selection and removal for App caches, Trash and Large files. App caches remove like developer caches. Emptying Trash rows opens an inline footer confirmation with a permanent-deletion warning and focus on Cancel. Large files are never picked by Select all, range selection or visual mode, always move to the trash, and require typing the item count in the inline confirmation before starting.
- GUI: new sidebar sections `Developer caches`, `App caches`, `Trash`, `System` and `Large files`, start-screen toggles for Trash, System caches and Large files, and `[keys]` `view.*` actions for the new sections.
- Docs: updated `docs/design.md`, `README.md`, `docs/report.schema.json` and `docs/config.example.toml` for the general cleanup sources (`cache` groups, `trash`, `system`, `big`) and `[keys]` defaults.
- Caches whose app is running (from the catalog's `processes`, read from `/proc` on Linux and `ps` on macOS) are marked `review` with a note to close the app first, so they are never selected in bulk while the app can write them back.
- Catalog: disk, code, GPU and shader caches of Chrome, Chromium, Brave, Edge, Vivaldi, Firefox and LibreWolf, and of Discord, Slack, VS Code, VSCodium, Signal, Obsidian, Element and Teams for Linux on Linux and macOS, plus Safari's cache on macOS as `review`. Every entry ends in a folder the profile cache allowlist permits; cookies, history, logins, extensions, IndexedDB and Local Storage are never listed, and a test checks the catalog for it.
- CLI: `kuizer big --clean` moves selected large files and old downloads to the trash, even with `delete.mode = "permanent"`. Nothing is selected without `--select large-file`, `old-download` or `all`, the prompt always asks for the item count to be typed (also with `delete.confirm = false`; `--yes` does not skip it), and a script confirms with `--count N` instead. Right before each removal the core checks again that the file kept its size and modification time, and refuses it otherwise.
- TUI: expanding and collapsing a history session use the shared keymap too (`history.toggle` on Enter and Space, `history.expand` on Right and `l`, `history.collapse` on Left and `h`), and the hints in the footer, the detail lines and the status messages name the configured keys instead of fixed ones.
- GUI: a scan also measures the trash, lists system package caches and finds large files and old downloads, each beside the folder walk and shown as its own step in the scan view. Large files come from the same walk as the artifacts, old downloads from the Downloads folder; both honor `scan.exclude`. Saved scans keep the new parts, and scans saved before them still load. The filter tooltip, the start screen and the space map legend now name the keys from `[keys]` instead of fixed ones.
- GUI: a Keys page in the settings lists every action by its `[keys]` name with its current keys, where it works and its defaults, and filters on name or key with `/`. Enter records the next key combination as the action's key, `a` adds one, `x` or Delete removes the picked key (Left and Right pick it) and `r` goes back to the defaults; Esc while recording changes nothing. An invalid key or one another action in the same scope already uses is refused next to the row and the old keys stay. Changes are written to `[keys]`, so the TUI uses them too, and work in the GUI at once.
- TUI: views on `5` to `7` for toolchains, Docker and Podman objects and git repositories (`view.toolchains`, `view.docker`, `view.repos`). Toolchains and Docker objects are selected and deleted like caches and always removed for good. The git view shows what `git gc` would free and the merged branches per repository; `c` and `C` run `git gc`, `b` and `B` delete merged branches after a confirmation that opens on Cancel (`git.gc`, `git.gc_all`, `git.branches`, `git.branches_all`). A selection with review items now asks for its item count to be typed in the TUI, and the help overlay lists the git and confirmation keys.
- TUI: views on `1` to `4` for artifacts, global caches, duplicates and scan issues, with the keys in the shared `[keys]` table (`view.artifacts`, `view.caches`, `view.duplicates`, `view.issues`). Caches can be selected and deleted like artifacts, each view with its own selection; duplicates and issues are reports. Caches and duplicates are only looked for once their view opens.
- GUI: the confirmation before merged git branches are deleted is no longer a centered modal. It rises in over the bottom of the list like the selection summary, opens with the focus on Cancel so an Enter right after asking deletes nothing, takes Tab, arrows and `hjkl` to move between Cancel and Delete, closes with Esc, and sinks away once answered.
- `appearance.zoom` holds the GUI interface size (50 to 200 percent). The zoom shortcuts and a new Interface size row in the settings write it to the config file, and the size saved by earlier versions moves there on first launch. The GUI settings gained Scanning, Duplicates, Git and Tools pages for scan roots, excludes, size thresholds, thread counts, `duplicates.*`, `git.*`, `toolchains.*` and `docker.*`; a typed value the config would refuse is reported next to the field and the old value stays.
- CLI: `scan`, `clean`, `cache`, `toolchain` and `docker` take repeatable `--rule`, `--project` and `--exclude` filters, and `cache`, `toolchain` and `docker` also `--category` and `--min-size`, before or after `clean`. Flags only narrow the config. `--json-lines` prints one candidate per line as the scan finds it, then a `"type": "summary"` line, for `scan` and the `cache`, `toolchain` and `docker` listings. The hidden `kuizer generate completions SHELL` and `kuizer generate man [--out DIR]` print shell completions and man pages for packagers.
- CLI: `--json-lines` also works on `clean`, `cache clean`, `toolchain clean` and `docker clean`. Each item is printed as a `"type": "removal"` line with its status as soon as it is removed or has failed, then a `"type": "summary"` line with the rest of the `--json` removal report; `--dry-run` prints every selected item as `would-remove`. Confirmation behaves as with `--json`. `docs/report.schema.json` describes the new `removalLine`.
- The CLI, the TUI and the GUI delete through one executor in the core, which revalidates each item, removes it, reports per item and records the history, one run per mode. When to ask before deleting (`review` items, projects with uncommitted changes, `delete.confirm`) is decided in the core for the CLI and the TUI. `kuizer clean`, `kuizer cache` and the GUI now remove files in parallel like the TUI, never two nested paths at once; toolchains and Docker objects still go one at a time.
- Packaging: the kuizer repository is a Homebrew tap (`brew tap remcostoeten/kuizer https://github.com/remcostoeten/kuizer`) with a formula for `kuizer` in `Formula/` and a cask for `kuizer-gui` in `Casks/`, which every release rewrites to point at its archives. `packaging/aur` holds PKGBUILDs for `kuizer` (built from source) and `kuizer-bin` (release binaries), both with the desktop app, its desktop file and icons. The formula and both PKGBUILDs install bash, zsh and fish completions and the man pages.
- Caches and toolchains are sized on one shared pool of `scan.size_threads` threads instead of one thread per item, and `scan.exclude` now also hides caches and toolchains in `kuizer cache`, `kuizer toolchain` and the dashboard, as it already did in the GUI. The GUI shows item ages in the same buckets as the TUI (`today`, `5d`, `3w`, `4mo`, `2y`), and which cleanups can go to the trash is decided in one place for both.
- `kuizer history`, the dashboard, `kuizer restore` and the GUI read what is restored and still in the trash through one core snapshot. A cleanup that was put back completely now shows `restored` in the `kuizer history` trash column instead of `emptied`, and "still in the trash" leaves out restored items. The GUI restores from a single trash listing and updates its history in memory instead of reading the history file again, and works out trash states and totals on the history thread instead of while drawing.
- GUI: after a cleanup the history tab adds the cleanup the core just recorded instead of reading the history file again, and keeps its trash states and totals current without listing the trash. It still reads the file again when the history could not be written.
- GUI: every list tells a scan that found nothing apart from filters that hide every row, instead of showing a blank table, and a failed scan offers Rescan and New scan with their keys. Both states fade in, instantly with `appearance.motion = false`.
- GUI: keys stay responsive on large scans. Stopping a scan keeps the results on screen as they are instead of filtering and rebuilding them, a saved scan, a duplicate search and saved duplicates leave out excluded paths on their worker thread, the chosen folder is resolved off the UI thread, the cursor in every list is found from its last row instead of a search through the list, and the command palette ranks and checks its commands once per query.
- GUI: motion durations live in one place and every state change animates in 150 ms or less; zooming the space map got faster (180 to 140 ms). Sidebar icons no longer move on hover, and bar slivers keep the same minimum size in every view.
- Permanent deletion empties read-only folders the user owns, such as the Go module cache, instead of failing on them. Folders owned by another user are still refused.
- `delete.mode = "trash"` is back as an opt-in, also as a switch in the GUI settings. Deletion stays permanent by default. In trash mode project artifacts and caches go to the trash; toolchains, Docker objects and git branches are still removed for good.
- GUI: deleting no longer asks. While anything is selected, a floating bar above the status bar sums up the selection (count, size, `review` items, and whether it is deleted for good or moved to the trash) with Clear and Delete. Enter, Delete, `d`, the Delete button and the row menu delete at once; a held key never does.
- GUI: the Duplicates, History and Issues lists are virtualized like the others and are no longer capped at 200 groups or 500 issues.
- GUI: deleted items no longer come back from the saved scan on the next launch.
- GUI: without a working GPU driver (no Vulkan), the app prints why it cannot start and points to the `kuizer` terminal UI instead of panicking.
- GUI: Enter, `d` and Delete act only on a selection. With nothing selected they remove nothing; a single row is deleted through its menu.
- GUI: settings are written one at a time, latest value first, and a failed write never undoes a newer change. A bad `scan.exclude` pattern no longer turns off the valid ones for caches and toolchains.
- TUI: holding Enter no longer confirms a deletion.
- `--idle` refuses ages too large to compute, and a project with an unreadable folder counts as unknown and never matches.
- Deletion refuses items the scan could not identify and parent folders that became symlinks. Branch deletion only succeeds while the branch still points at the checked commit. Volta removal keeps every other protection.
- History keeps non-UTF-8 paths, retries a failed write in the same run, and Ctrl-C during a removal finishes the current item and saves the history. A second Ctrl-C exits at once.
- A config that cannot be read falls back to cautious deletion with a warning.
- GUI: items can be deleted while a scan is still running. Rows the running scan found are available at once; rows shown from an earlier scan unlock when the scan replaces their list. Deletion runs in the background, its rows dim until they are gone, and the lists stay usable.
- GUI: Shift+click selects every row from the cursor row to the clicked one. A click or Ctrl+click toggles a single row.
- `appearance.accent` picks the accent color of the desktop app: `purple` (default), `blue`, `teal` or `pink`, in both themes. It is also in the settings under General.
- GUI: a count before a motion repeats it (`10j`, `3` then Page Down, `5G` for row 5), and `v` starts visual mode, where every motion selects the rows it passes until Esc.
- GUI: neutral grey surfaces, an iris accent, 2px and 4px corners, and uppercase monospace labels for column headings and card titles. Text uses Schibsted Grotesk, now bundled with the app, and labels IBM Plex Mono when it is installed. The keyboard cursor row has a stronger tint.
- GUI: deleting animates. Marked and deleting rows fade into each other, and removed rows fade out instead of vanishing. Instant with `appearance.motion = false`.
- GUI and TUI: the status bar always shows the current mode (Normal, Visual, Filter, Confirm and so on), with a typed count next to it in the GUI.
- GUI: a control's tooltip also opens when the keyboard focus ring rests on it. Tab moves between the buttons of the branch-deletion dialog.
- GUI: the Overview has a "Biggest safe wins" card. `w` selects the largest safe project artifacts and opens their list, without deleting anything.
- `appearance.density` is `comfortable` (default) or `compact`, also in the settings. Rows and vertical padding are tighter than before in both.
- GUI: Space moves the cursor on to the next unselected row, so it can be pressed again and again. Selected rows have a softer tint.
- GUI: Select all takes `safe` items first, a further press adds `review` items, and the next clears. A list with only `review` items asks first, and the status bar shows when `review` items are selected.
- GUI: vim motions work in the space map, the shortcuts overlay, the branch dialog and the focus ring.
- GUI: saved scans and their duplicate results are pruned as pairs. Orphaned results and stale temp files are removed.
- GUI: recent folders keep non-UTF-8 paths, and `xdg-open` can no longer hang a reveal.
- TUI: Esc backs out one level and never quits. Quitting during a deletion asks first.
- TUI: `P` selects a project's `safe` items first, a second press adds `review` items, and a third clears.
- CLI: `cache clean`, `toolchain clean` and `docker clean` replace `--clean`, which stays as a hidden alias for one release.
- CLI: `delete.confirm = false` is honored, except for `review` items and projects with uncommitted changes or an unknown git state.
- CLI: `--category` and `--min-size` narrow the config instead of replacing it. `history` and `restore` honor `--config`.
- `--idle` counts activity in nested projects toward their monorepo root.
- Removal errors and other external text can no longer inject terminal escape sequences.
- A permission error on one folder no longer turns off `openat2` for the rest of the deletion.
- A failed thread spawn no longer aborts the app, and failed repository inspections are reported.
- `scan.size_threads` above 64 is capped with a warning, and `docs/config.example.toml` lists every key.
- Release binary sizes: `kuizer` 5.5 MB, `kuizer-gui` 19.8 MB.

## [0.1.3] - 2026-11-07

- GUI: settings in the sidebar footer and behind Ctrl+, with a light theme, a motion switch and sidebar options; one toolbar per section; Shift+1 to Shift+9 switch sections; Escape stops a scan and keeps the results found so far; tooltips anchor to their trigger.
- Documentation at kuizer.app/docs.
- Deletion is always permanent. Trash mode, the `delete.mode` key, `--permanent`, the TUI `t` toggle and the GUI undo bar are gone; `delete.confirm` now defaults to `true`. `kuizer restore` still brings back runs that older versions moved to the trash.
- A folder your user cannot remove, such as a `node_modules` installed with `sudo`, is refused before anything is touched, with the owner and how to remove it instead of a raw permission error.
- The packaged `kuizer` binary is 5.15 MB and `kuizer-gui` is 17.59 MB.

## [0.1.2] - 2026-10-24

- Toolchain versions, Docker and Podman objects, and git repositories with their `git gc` gain and merged branches, in the CLI and the GUI.
- GUI: command palette and full keyboard control, right-click menu, undo after a trash run, space map with zoom, dashboard charts, custom window decorations on macOS and Linux, zoom with Ctrl and the scroll wheel, tooltips, scan progress, shift-select, a new palette and icon, and reopening with the previous scan.
- Faster scan with streaming results in the GUI; Docker queries run side by side.
- Ctrl+Q quits the GUI and the TUI.
- Releases publish to crates.io.
- The packaged `kuizer` binary is 5.15 MB and `kuizer-gui` is 17.31 MB.

## [0.1.1] - 2026-10-17

- `--idle` for `scan` and `clean`.
- Detection rules for twelve more ecosystems.
- GUI start screen with folder choice and scan options.
- Releases built with cargo-dist: shell installers, an npm package and prebuilt binaries for Linux and macOS.
- CI builds and tests on macOS.
- The packaged `kuizer` binary is 4.79 MB and `kuizer-gui` is 16.33 MB.

## [0.1.0] - 2026-10-16

First release: `scan`, `clean`, `cache`, `duplicates`, `history` and `restore`, the HTML report and dashboard, a terminal UI and a desktop app, with deletion to the trash and the safety checks.

- The packaged `kuizer` binary is 4.71 MB and `kuizer-gui` is 16.26 MB.
