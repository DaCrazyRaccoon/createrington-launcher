## v0.6.0 (2026-12-06)

### Added

- Add a translate window beside the launcher, opened from the Help translate row in Settings, that shows each translation in the launcher as it is typed (left out of production builds)
- List the texts on the launcher's screen in the translate window, with Alt + click to open one, and every text of the launcher with a search and filters
- Write a counted text in the translate window in one box per number form, without typing braces
- Keep a translator's work between starts, save it as a `.po` file and open a `.po` file to continue from

### Internal

- Move the translation tooling into a new `@createrington/translate` workspace package, and check in CI that a production build carries no translate window
- Name the number of every counted text in the language files in place of `{0}`

## v0.5.9 (2026-12-05)

### Added

- Add a Language setting under Appearance with Czech, French, German and Slovak, showing how much of each is translated and falling back to English for the rest
- Add a Help translate row to Settings that opens the page where the launcher's translations are written
- Start a new skin from a blank one, the applied skin or a trending one
- Ship the license and the third-party notices with every installer

### Changed

- Add a skin through one Add dialog with Import, Player and New tabs, in place of the three buttons of the Skins page
- Remove the shared game files (Java, the Minecraft client, the loaders) when the launcher is uninstalled on Windows, keeping the instances, settings and logs
- Shorten and unify the wording across the window and in the messages from the launcher, including the Discord status and American English window buttons

### Fixed

- Show "Could not load the versions" or "Could not load the project" instead of a generic failure on a mod's page
- Fix the text of the Copy parts button in the skin editor sitting off center

### Internal

- Put every text of the window through a translation library, with `pnpm locales` to keep the language files in step and `pnpm locales:check` to refuse a broken translation
- Name every file under `src/` in kebab-case, held by a lint rule
- State the license of the launcher and the notices of the code taken from other mods, and add a readme, a contributing guide and issue templates
- Check the translations and the crates of a pull request from outside contributors
- Remove the `xtask` crate, and drop the em dash and comment checks
- Update `cross-spawn` for its command injection advisory and record the unreachable `tar` advisories as ignored in the audit

## v0.5.8 (2026-11-29)

### Fixed

- Fix the launcher closing without a message on Windows while installing or updating a mod
- Fix mods not being addable to a new custom instance right away; content management is now on for it, and existing instances, copies and imports keep what they had
- Fix a context menu (Servers, Library, Skins) opening at the place of the previous menu while that one is still open or fading out
- Fix an open context menu ending up next to another row: the page behind it no longer scrolls on wheel or touch

### Internal

- Deny `clippy::large_futures` in the workspace with a threshold of 40,960 bytes, so a future too large for the main thread's stack fails CI

## v0.5.7 (2026-11-29)

### Added

- Add "Update later" to the Updating screen, which stops the download and goes on with the start while the update stays on offer
- Ask before deleting the old logs

### Changed

- Use icon buttons in Settings and an instance's Options, each named for screen readers, and name the rows after their action
- Use one wording per action across the window: no dots on progress labels, "Show in folder", "Choose a file", "(edited)", "could not be read", and Remove for downloads history entries
- Say that a content file is deleted for good when deleting it

### Fixed

- Fix an update download that brings nothing holding the window for up to ten minutes; it now fails after 30 seconds
- Fix a launcher update cutting off the backups, the post-exit command and the playtime: no update while a game runs, and no game start while the launcher is being replaced
- Keep the sign-in screen's column still when an update fails
- Fix world backups, the post-exit command and the last minutes of playtime being lost when the window is closed while a game runs; the launcher now stays hidden until the run is over
- Bring the window of a hidden launcher back after a crash
- Fix Stop, the playtime, the backups and the post-exit command not working at the next start for the game of a launcher that was ended or crashed
- Back up the worlds of a game that ended while its launcher was ended or crashed, at the next start
- Fix a hidden launcher ending after a game, instead of coming back, while a run of an instance, a change of a world or the download of its update is still on
- Fix a slow connection from a second start of the launcher delaying a later start or a shortcut's game; it is now read within two seconds
- Leave a world the instance already has to the player on update and Repair, and bring in a starter world that is missing as a whole
- Install an update that turns a folder of the pack into a file
- Refuse an update that the player's files are in the way of, before the installed release is touched, naming what to move ("Files in the way" on the Downloads page)
- Fix a pack that spells one file twice leaving the instance not installed; a pack path with an empty name (`config//a.txt`) is now refused while planning
- Keep the files that other Forge and NeoForge builds of the same Minecraft version run on in place while a loader installs
- Keep the marker of a part that lost files until it is installed again
- Remove the half-copied worlds of an import when its copy fails, is cancelled or was cut off
- Fix installing mods using up the app's batch file limit: the few dependencies of a CurseForge mod are now planned through single file requests
- Resolve the dependencies of a Modrinth listing for the page shown only, with a limit per version and per page
- Fix a world replaced by a restore being hidden and deleted by the next Replace when the recycle bin does not take it; it is now kept, listed as "(replaced)" and the player is told
- Fix the launcher ending on Windows when restoring a backup whose world or files have non-Latin or accented names (zip 9.2.3)
- Fix the launcher ending when backing up or duplicating a world with very deep folders
- Keep the active account when the browser sign-in of another one finishes while something downloads
- Fix a stray or silent connection to the sign-in listener ending or delaying the Microsoft sign-in
- Fix a power cut costing the sign-in: the tokens of the Windows vault and the list of accounts are written to the disk before they get their names
- Show the text of a desktop notification on Linux as it is instead of as markup
- Show the Skins entry in the Library sidebar only, since a skin belongs to the account
- Fix the AppImage and the .deb not starting on Ubuntu 22.04 and Debian 12, by building the Linux packages from the libraries of Ubuntu 22.04
- Fail a job whose packages come from another release than its container

### Security

- Download a manual update (after a failed update, or any update of a .deb install) in the launcher instead of the browser, checked against the channel key and saved to the Downloads folder
- Offer no download for an update that failed its safety check
- Refuse an update whose file is the package of another system (Windows setup, AppImage, .deb) before it is installed or saved
- Drop the download of an update once it passes the size the app names for it, or 512 MiB when none is named, so an endless download no longer fills the memory
- Name only the program of a pre-launch, wrapper or post-exit command in the logs, without its arguments or the output of a failed hook
- Refuse a pack that names one of the launcher's own files the way Windows opens it under another name (a dot or space at the end, a stream, a short name)
- Refuse device names and colons in pack paths
- Keep the player's options.txt and servers.dat in whatever case a pack names them
- Stop an import note the launcher could not have written, or a record of added content outside the content folders, from copying or removing files outside the instance
- Write downloaded files, processor outputs and records to the disk before they get their names, so a record that outlives a power cut lists files that did
- Install the file a blocked CurseForge file was matched to by its SHA-1 instead of the primary file of its Modrinth version
- Refuse an install whose file is no longer the one shown
- Fix crafted text in a Markdown description freezing the window
- Refuse a backup of more than 200,000 entries or one that does not fit on the drive before anything is written
- Read no more than 64 MiB of a level.dat
- Fix a small schematic file asking for gigabytes of memory: what is built from it is held to a budget, and lists longer than the file are refused
- Fix a crafted schematic ending the launcher: no strut beam is drawn past the 30 blocks a strut reaches, and meshes stop building at their limit
- End a stored sign-in that answers for another player, keeping none of its tokens
- Keep only the first lines of a server's message, limit icons, names and addresses, list the first 100 servers of an instance and ask eight at a time
- Take at most forty trending skins, check their arms eight at a time, and refuse a file or picture larger than a skin before it is read whole
- Refuse a modpack picture with a side over 4096 pixels for a shortcut, which then shows the launcher's own icon
- Refuse a Discord reply that is no object, which ended the launcher, and end each exchange with Discord after five seconds

### Internal

- Announce a release with the size of its file

## v0.5.6 (2026-11-26)

### Added

- Add a Skins page, opened from the sidebar, with a turning model of the worn skin, the player's kept skins, the default skins and the skins trending this week
- Wear any skin on the Skins page with classic or slim arms, add a skin from a file, name, rename and remove a kept skin, and look up any player's skin by name
- Apply a skin change only once the game is closed; the game shows the new skin at its next start
- Keep the list of trending skins on disk between starts
- Add a skin editor that paints on the flat sheet or on the model, with pencil, eraser, fill, colour pick, replace a colour everywhere, lighten and darken, mirror, and undo and redo
- Zoom, show a pixel grid, show parts alone or the player taken apart, pick the layer, and paint only what is shown in the skin editor
- Take parts from another kept or player's skin in the skin editor, and list the skin's most used colours and the ones painted with
- Keep a painted skin in place of the one it came from or save it as a file, and ask before leaving the skin editor with unsaved paint
- Show "Picking a skin" as the Discord activity while the Skins page is open
- Duplicate an instance from the Library and its Options page, with its mods, config and options and, when picked, its worlds with their backups, without downloading anything again
- Show a duplicate as Copying while the copy runs, refuse it while a world of the instance is being changed, and leave no instance behind when the copy is cancelled or fails

### Fixed

- Fix a modpack added from a site still being found among the instances when its run ends after a failed or cancelled download

## v0.5.5 (2026-11-25)

### Added

- Ask before an import whether to make a new copy or replace the instance the launcher already has of the same modpack, with a pick when there are several
- Remove the old instance on Replace only once the import is installed and copied, and name one that cannot be removed then (for example while its game runs) in a notice
- Ask before deleting a screenshot from the screenshot viewer

### Changed

- Hold off CurseForge and Modrinth requests for at most five minutes (Modrinth for up to an hour before), read a Retry-After given as a date and log a site that could not be reached

### Removed

- Drop the move of the memory setting out of an instance's file: a memory value an old instance file still holds is no longer applied and stays in the file

### Fixed

- Fix an import linked to a modpack (also the Createrington pack) writing another launcher's config, kubejs, options.txt, servers.dat and map data into the launcher's own instance, not a new one
- Fix an imported jar whose name holds a colon ending up as a second copy of a mod
- Offer no update below the player's release level when the installed file is no longer among a project's newest files, and show the installed version instead
- Refuse a content change in Rust while content management is off for the instance
- Show "A download did not match its published hash. Try again." for a published hash file that holds no hash, on every mod loader
- Say in Settings, on the Options page and in the Library when they could not be read, and leave out the Settings rows that need what failed
- Keep the Library's place while it loads
- Say on the Contents page when its updates could not be checked, and cut a long notice above the contents off with its full text in a tooltip
- Show why a list could not be read, in the words Rust gave, on Contents, Saves, Schematics, Screenshots, Servers and Versions
- Tell the player when Stop, Cancel, the apply page or a link could not be opened
- Confirm removing unused game files and clearing the cache with a red button
- Keep the summary and the file name in the schematic save dialog while it closes, and forget a name typed and cancelled when the world rename dialog opens again
- Keep a newer pending request, such as a join, when the main screen forgets the one it carried out
- Show a server name with an emoji as the player typed it
- Look for javaw and read the machine's memory off the async runtime
- Start the Java that is asked its version like every other command, waiting out a file still open for writing
- Never offer a shortcut under the name of a Windows device (CON, NUL, COM1), prefixing it with `_` as the instance folder already is
- Fix work that never answered being named a full disk or a file that could not be read in install, saves, schematics, screenshots and shortcuts; it is now named Stopped and logged
- Write every failed command into launcher.log with its whole chain of causes, without writing a sign-in failure twice
- Stop reading an instances folder that could not be read as one without instances, and say what failed in the schematic viewer instead of asking to install the modpack

### Security

- Refuse a backslash in every relative path of a pack and a slash in every plain name, on every system
- Count the nesting depth of a structure correctly inside sub-levels, entities and contraptions, so the schematic reader's nesting limit holds there
- Update url to 2.5.9 for RUSTSEC-2026-0592 and cookie to 0.18.3 for RUSTSEC-2026-0594

### Internal

- Build confirmations from ConfirmDialog, blocked controls from Blocked, lists from useLoaded, and give sizes, days, counted nouns, loader names and content kinds one formatter each
- Move components and hooks with one owner into that page's folder, and share the site search, the Versions table and the viewer shell between their pages
- Move the game's tag format reader into launcher-nbt, the SQLite stores behind one Db wrapper, and the clock, file writes, size walker, name checks and blocking helpers into launcher-core
- Put account tokens behind one Token enum, keep fields a newer launcher wrote in the accounts file, and name every event in one generated enum
- Give pnpm perf a fast build profile of its own
- Share the CI steps of both staging jobs through scripts and actions, and generate only the types the window names

## v0.5.4 (2026-11-18)

### Security

- Update rustix to 1.1.6 for RUSTSEC-2026-0486, and typescript-eslint to pick up the fixed minimatch
- Pin the workflow actions and cargo-xwin to fixed versions

### Internal

- Replace chrono, now unmaintained (RUSTSEC-2026-0543), with jiff for the times read by saves, screenshots, sign-in, diagnostics and imports
- Hand saves, schematics and screenshots the function that discards a deleted file, so the shell passes the recycle bin and tests run the same code path
- Keep the shared dependency versions in the workspace manifest
- Add a test support crate with a scratch folder, a fake site and `until`, and move every crate's tests onto it
- Turn on workspace lints for `unwrap`, `expect`, `panic`, undocumented `unsafe` and unreachable `pub`, with a reason on each long argument list and each `unsafe` block
- Add CI checks for file sizes, commit subjects (also in the commit-msg hook), version files that disagree and crate manifests that name Tauri
- Enforce the UI import, fetch, native title and class name rules by lint

## v0.5.3 (2026-11-15)

### Removed

- Drop the update tooltips from the sidebar's Versions and Contents entries, keeping the update count for screen readers

### Fixed

- Fix a sign-in that fails halfway leaving Xbox, XSTS and Minecraft tokens behind
- Clear every kept token of a removed account even when one of them cannot be removed, and report the first failure
- Fix a cancelled sign-in counting as a failure that ends the stored sign-in
- Fix the launcher not seeing the window of a game that a wrapper command starts, and Stop not ending it together with the wrapper
- Look for the game's window off the async runtime and retry the start while a just-written wrapper script is still open for writing
- Fix a launcher settings file that is not valid being reset when the window stores its last view or the launcher only reads it
- Keep the main action, the finished install toast's Play and a removal with the instance they were started for when another instance is opened meanwhile
- Send a player who has to apply to the apply page from the Library's Continue banner
- Show the fresh contents after a list served from an old cache instead of keeping the stale one
- Give Add instance each site's own categories, clear the filters when the site changes, and name the default sort CurseForge uses for a modpack search without a text
- Stop the import step from naming a modpack install for an instance that has none, and name the launcher that was asked when its folders are not known
- Round memory values in gigabytes to a tenth, including the memory an import shows
- Keep the version in the title while the older-version alert on Versions fades out
- Place a screenshot the game did not name by its local modified time instead of UTC
- Say why a screenshot could not be deleted or copied, and notice an instance that vanished while Screenshots was open
- Keep the listed worlds when their sizes cannot be measured
- Fix a player's own backup of a world whose folder ends in .auto being pruned as an automatic backup
- Remove the file of a schematic import that fails halfway
- Stop the schematic viewer's keyboard shortcuts while one of its own dialogs is open
- Write a schematic, thumbnail or block that fails to draw into launcher.log
- Clear the thumbnails of screenshots and schematics with the cache, and count them in the cache size

## v0.5.2 (2026-11-12)

### Added

- Draw the beams between the struts of Create: More Girder and Bits 'n Bobs, cut at the face a strut hangs on and with a slight sag on Bits 'n Bobs cables
- Count each More Girder strut's share of its beams in the materials list
- Draw the end brackets of lying girders, stacked More Girder beam poles, the shaft inside a girder around a shaft, and the brackets that hold shafts, cogwheels and pipes
- Paint More Girder's copycat girders, struts and brackets with the textures of the block they copy

### Changed

- Speed up opening a schematic, and stop an animation from rebuilding every chunk

### Fixed

- Count More Girder blocks the way the schematicannon does (a girder around a shaft, a copycat and the block it copies, and the bracket of a held shaft, cogwheel or pipe)
- Fix the chunk buffers, texture atlas, lines and shader programs of a closed schematic staying on the GPU until the viewer closes

## v0.5.1 (2026-11-11)

### Added

- Stay signed in and play while Microsoft cannot be reached, as long as the last Minecraft token lasts, retrying the sign-in every minute and when the network returns
- Keep every token of the sign-in chain with its lifetime and renew only the ones that ran out, falling back to a full Microsoft sign-in when a kept token is refused
- Resume an interrupted download with a range request instead of starting over, still verifying the whole file against its SHA-1
- Draw and count the sub-levels of a schematic saved with Sable, placed and turned as they were saved
- Draw and count the entities of a schematic, including the blocks a contraption carries
- Keep five launcher logs of 5 MB each and add a Verbose logging switch in Troubleshooting
- Put the whole bug report in the diagnostic info (system, instances, masked settings and the end of the launcher and game logs) and save it as a file
- Tell the player on the next start that the launcher crashed, with a button that opens Troubleshooting
- Announce install, update and sign-in progress and failures to screen readers, and mark loading lists as busy
- Draw only the rows and tiles near the window in the Contents and Downloads tables and the screenshot and schematic grids, and load only the thumbnails that stay in view

### Removed

- Remove the footer about blocks that are not drawn from the materials list

### Fixed

- Fix long refresh tokens being refused on Windows: sign-in tokens are now stored in DPAPI protected files instead of Credential Manager
- Fix an install, update, repair or content install dropping to "Preparing..." at 0% when it ends
- Count a schematic's materials the way the schematicannon does: copycats, layered blocks, double slabs, door and bed halves and wall blocks count as the items they take
- List every state of a block under the item it asks for and count the crops of Farmer's Delight as their seeds
- Swap any block from the materials list, asking which block to swap on a row that stands for several, and list the blocks the schematicannon skips under their own heading
- Write failures of the window itself into the launcher log
- Offer the installer link and name the cause when the launcher cannot update itself, instead of leaving Retry as the only way out
- Show why the instances could not be read, with a retry and a button that opens the data folder
- Keep a settings file that holds nothing valid as `.broken` and tell the player once

### Security

- Stop the window from opening addresses through the opener plugin
- Bundle the patched SQLite through rusqlite 0.41 and move off yanked crates

### Internal

- Write the startup timings to the log on every start and add `pnpm perf` with a performance baseline
- Follow the status of installs, downloads, the game, the sign-in and launcher updates through events instead of asking on a timer
- Refuse comments in UI code, doc comments on private items and em dashes with lint checks
- Check every text file out with LF line endings and write only the generated types that changed
- Raise the entry bundle budget to 1000 kB

## v0.5.0 (2026-11-08)

### Added

- Open Settings in a window with a section sidebar, a search that jumps to and highlights the row it finds, and a footer with the launcher version and channel
- Add a Save and Revert bar to Settings and an instance's Options page: changes wait until they are saved, and leaving with unsaved changes is refused
- Set memory, the Java runtime, Java arguments and environment variables as launcher-wide defaults that each instance follows unless it switches a row to Custom
- Set the game window size and fullscreen launcher-wide with an override per instance
- Choose whether the launcher stays open, minimises or closes while the game runs and whether it comes back when the game closes
- Run a pre-launch command, a wrapper and a post-exit command around every game start, with the instance's name, folder and Java as variables and an override per instance
- Back up the worlds played once the game closes, keeping the last few automatic backups, with an override per instance and a marker on the Saves page
- Add a Content section: the release level that counts as an update, the site and sources of Add content and Add instance, and an update check as soon as an instance opens
- Add an Appearance section with dark, light, OLED black and system themes shown as preview cards, an interface scale, reduced motion and a switch for the system window frame
- Add Preferences for the start page and for which sidebar entries show
- Add an Updates and notifications section with automatic launcher updates installed on the start screen and a switch for the release notes after an update
- Add a switch per notice (finished and failed installs, available updates, game crashes), which also reaches the desktop while the window is in the background
- Move Discord Rich Presence and the CurseForge API key into an Integrations section
- Add separate switches for showing the instance and the server on Discord; the server stays off until turned on and asks first
- Add a Storage section with a usage breakdown per instance and per shared folder, parallel downloads, and actions that free unused game files, old logs and the cache
- Add a Troubleshooting section to open the log and data folders, clear the cache, copy diagnostic info, share the launcher log, reinstall Java and reset all settings
- Sign in with several Microsoft accounts, switch between them from the player menu and sign out of each from Settings, moving the existing sign-in over at the first start

### Changed

- Call the staging channel "preview" on the start screen and in Settings

### Fixed

- Keep the update arrow on the Contents entry after leaving the Contents page while the instance stays open
- Ask before discarding swapped blocks with Revert in the schematic viewer, not only when leaving it
- Draw tooltip text above the arrow so descenders are no longer cut off
- Mark every destructive action in red
- Say "instance" for the player's copy (its worlds, content, options and removal) and keep "modpack" for what is downloaded

### Internal

- Draw rows, list rows, search fields, pills, dialog bands, toasts, empty and failed states through shared components and colour tokens
- Refuse raw colours in the UI with a lint rule
- Update @createrington/ui to 0.14.2

## v0.4.9 (2026-11-02)

### Fixed

- Ask for confirmation before deleting a schematic, showing its name in a dialog that sends it to the recycle bin

## v0.4.8 (2026-11-02)

### Added

- Create desktop shortcuts that start a modpack, join a server, or open a singleplayer world without showing the launcher
- Add right-click context menus on the library, servers, and saves pages for quick actions and shortcut creation
- Block browser-native keys and the context menu in production builds, matching physical key codes so it works on non-Latin layouts
- Show the launcher window with a message when a shortcut cannot start because the modpack is missing or another game is running
- Fall back to the launcher icon for Linux shortcuts when the modpack has none, and clean up shortcut icons when a modpack is removed
- Require the folder token before a second launcher instance can hand over launch arguments

### Fixed

- Wrap long toast messages instead of cutting them off at the edge
- Fit the servers and versions tables within the smallest window size

## v0.4.7 (2026-11-01)

### Added

- Animate schematics in the viewer with a playback bar that steps through layers and explodes the build apart
- Colour the sunlight through a day cycle, warm and dim at the horizon and white at noon
- Record the viewer as a video and save it to the Videos folder
- Swap a schematic's blocks from the materials list, replacing one material with another while keeping block properties
- Save a modified schematic over its file or as a new one
- Draw Create and Steam 'n' Rails train bogeys in the schematic viewer
- Draw Create: Blocks & Bogies bogeys with their assembly styles
- Draw blocks whose own model is an OBJ (such as Steam 'n' Rails boilers)
- Draw the flaps Create hangs over funnels and belt tunnels
- Draw Create belts and Frogports with their casings and dye colours
- Draw copycat bytes, corner slices, vertical half layers, and Rails copycat headstocks
- Draw a block entity's item model when it holds the parts its mod draws in code
- Always ghost the other blocks around a selection instead of a separate x-ray toggle
- Clear the picked material with a right-click in Pick mode
- Show a keyboard shortcut as a key cap in its tooltip
- Save a recorded video to the Videos folder and show it there

### Fixed

- Draw the water of waterlogged blocks behind the block in the translucent pass
- Keep the water of a waterlogged block that draws nothing of its own
- Count lava as dry when culling water around waterlogged blocks
- Build OBJ meshes only for palette blocks, not copycat materials
- Pick a blockstate's models the way deepslate picks them
- Swap a multipart block's model for its item only when one unconditional part names it
- Keep a copycat's own block model out of the schematic so only the copy is drawn
- Leave blocks that are already a swap's target out of a family swap
- Swap the family the picker names, and only for a block of the same kind
- Refuse a Windows device name such as nul for a new schematic file name
- Sync an overwritten schematic to disk before it replaces the file
- Face a frogport the way it was placed when its target cannot be read
- Read a tunnel's flaps list at the depth of the other block data lists
- Cap the mesh data and leave out a mesh that would exceed it
- Size another mod's bogey by the words of its path only
- Build meshes only for the models a part draws
- Open a schematic without its bogey parts when the mesh data cannot be read
- Centre a tooltip's key cap on its line and keep the tooltip as tall as a plain one
- Draw every viewer control like the camera tabs, rounded with the same hover and active state
- Let every layer land before the next starts so a layer step cuts cleanly
- Build the usual meshes again when the timeline is scrubbed to its end
- Draw the exploded view exactly whole at both ends of its timeline
- Keep the playback position out of React state so a frame redraws only the track
- Give the view buttons the tabs' rounded active state and centre the keys
- Send a recorded video to the launcher as raw bytes with its name in a header

## v0.4.6 (2026-11-01)

### Fixed

- Fix right-click on the schematic viewer opening the browser image menu over the canvas

## v0.4.5 (2026-10-31)

### Added

- Show an instance's schematics in a new Schematics section with a 3D viewer that renders blocks from the instance's jars
- Orbit, fly, and walk through a schematic with smooth camera controls and keyboard shortcuts
- Light schematics with a sun, smooth block lighting, and cast shadows
- Inspect blocks by clicking, highlight all blocks of a material, and toggle an x-ray mode to see through walls
- Capture the current view as a screenshot and save it to the instance's screenshots folder
- Add drag and pick tools, layer controls, and a control bar with icon modes to the schematic viewer
- Draw copycat blocks from the block they copy so decorated schematics render correctly
- Keep schematic thumbnails on disk and serve them by URL through the atlas
- Show a "Show" action on the capture toast that navigates to the Screenshots page
- Save a picture the window drew (such as a schematic capture) into the screenshots folder with a timestamped name

### Fixed

- Show the grabbing cursor while the middle button drags in Pick mode
- Draw a thumbnail only once when the list changes while a draw is in progress
- Keep the atlas object URL alive for as long as its view needs it
- Fix toasts being hidden behind the canvas of a schematic viewer
- Clean a capture's file name instead of refusing characters the file system does not allow
- Stop cutting a download whose body is smaller than the pace window when it arrives after a wait
- Let installer and forge processor tests fail with the run's own error instead of a race-dependent timeout

### Internal

- Budget the entry chunk and each lazy chunk separately instead of one combined JavaScript limit

## v0.4.4 (2026-10-28)

### Added

- Put the Contents section first on the Options page, above the Game section

### Fixed

- Count the modpack zip download into the install progress instead of downloading it with no visible progress
- Show the loader installer download as its own step with a progress bar instead of stalling visibly while it fetches
- Count the loader's post-download processors as files in the progress bar so testers can see each one complete
- Show a "Preparing" step with download figures while the launcher plans what the game needs, instead of jumping straight to a percentage
- Show the installed version immediately after a run finishes instead of waiting for a round-trip to the app, then check in the background
- Recognise a Createrington modpack imported into the CurseForge app from its zip file, even when the instance has no linked project

## v0.4.3 (2026-10-27)

### Fixed

- Let players join a server the launcher cannot ping instead of disabling the Join button when the server appears offline

## v0.4.2 (2026-10-26)

### Added

- Import mods, resource packs, and shaders from local .jar and .zip files via a new Import tab in the Add Content dialog, with drag-and-drop onto the window and a file picker
- Identify imported files by hash against Modrinth and CurseForge, showing the matched project and version and whether the file replaces an entry or is already installed
- Clean up shared game files (Java runtimes, Minecraft versions, loader libraries) that no installed instance uses, after every install, update, or removal

### Fixed

- Re-plan imported files after a partial add failure so the file list stays accurate for the next attempt
- Replace an existing content entry by file name during import before a second copy of the same mod is added
- Skip loose files among the instance folders and exclude newly created instances when tidying the shared folder

### Internal

- Match file hashes independently of the content listing entries when identifying content
- Raise the JavaScript bundle size budget to 1000 kB

## v0.4.1 (2026-10-26)

### Fixed

- Cross-fade between pages and instances instead of briefly going blank, and fade images in as they load
- Prevent truncated text from clipping the bottom of letters like g, p, and y across the sidebar, downloads bar, toasts, and modpack lists
- Show the Createrington wordmark on the continue banner only for Createrington's own pack, falling back to an icon and name for third-party packs
- Keep the capital M in "Minecraft" in the Java runtime description on the options page
- Fall back to a placeholder icon when a world or server icon fails to load instead of showing a broken image
- Reserve the correct aspect ratio for the pack wordmark on the overview page to prevent layout shift while loading
- Wait for play times before rendering the library list so the sort order and continue banner are correct from the start

### Internal

- Upgrade the zip crate from 8 to 9 and remove the security advisory exceptions that the upgrade resolves

## v0.4.0 (2026-10-26)

### Added

- Import instances from the CurseForge app, Modrinth App, or Prism Launcher via a new Import tab with a launcher sidebar, instance list, and per-category content picker
- Add a Saves page listing every world in an instance with its icon, name, game mode, version, play time, and size
- Add backup, duplicate, rename, delete, seed copy, and open-folder actions for a world on the Saves page
- Add a Backups tab on the saves page with per-world filtering by folder name, restore as copy or replace, and delete to recycle bin
- Play a world directly from the saves page using QuickPlay, with an "In game" badge on the active world and retry on failure
- Search worlds and backups by name or folder
- Add a Java runtime picker, extra JVM arguments, and environment variables per modpack to the Options page, each with a toggle and a reset-to-defaults button
- Name the specific refused JVM flag in the crash notice and offer a "Turn off arguments" button
- Show "Looking at worlds" in Discord Rich Presence on the saves page
- Show file count alongside download size on the progress bar during installs, imports, and repairs
- Scan the CurseForge app, Modrinth App, and Prism Launcher for their instances, listing worlds, mods, settings, and other content with item counts and sizes
- Find the CurseForge app's instances even when the player moved their Minecraft folder
- Read the Modrinth App's instances while it is running
- Copy selected content from another launcher into a new instance: worlds, options, servers, screenshots, resource packs, shaders, configs, schematics, KubeJS scripts, mods, memory, other files
- Carry only player-added jars in a CurseForge import when the source tracks which mods belong to the modpack
- Add a world management crate with level.dat parsing, backups as timestamped zips, restore, duplicate, rename within 32 characters, and delete to recycle bin
- Serve world icons through a custom "world://" protocol with caching
- Detect the version and vendor of a chosen Java binary, preferring javaw on Windows
- Refuse JVM arguments that conflict with launcher-managed flags or have unclosed quotes, naming the refused flag and blaming custom arguments only when they are on
- Mask the value of system properties whose name contains secret, token, password, key, or auth in the game startup log
- Add Tauri commands to scan other launchers, start an import, and list, back up, restore, duplicate, rename and delete worlds and copy their seeds
- Add Tauri commands for reading and writing JVM settings per modpack
- Prevent an import into an instance whose previous import has not finished

## v0.3.9 (2026-10-25)

### Added

- Add a setting for the number of parallel downloads in Settings
- Add NeoForge support for Minecraft 1.20.1
- Cache search results per site for a few minutes so repeated queries skip the network

### Fixed

- Wait for a typing pause and at least two characters before a content search, and cache recent results for a few minutes
- Show a toast when a folder cannot be opened, and show toasts on every screen
- Start the update install only once per click burst and show a running install the shell already owns
- Show the stored download count again when a change could not be saved
- Do not start the game when the pre-Play check failed
- Count the retry wait from the moment it changes
- Show the message of a typed update failure
- Set the executable bit on a Java runtime installed on Linux
- Extract pack overrides to disk instead of buffering them in memory
- Refuse a game start while any installer run holds the instance or a repair is running
- Retry a hash mismatch once instead of three times like a network fault
- Honour the app's rate limit and recognise HTTP 426 by status
- Remember the newest release per pack and re-check on window focus and before Play
- Cut a download whose body stops keeping pace instead of hanging
- Read the listed files of a dependency level in one request instead of one per file
- Resolve Modrinth dependencies named by version in one batch
- Ask the app while CurseForge holds the player's key off, keeping its error when the app cannot answer
- Hand the listed offer to the instance command when installing from Featured
- Check for aged pack projects once a day per instance instead of per file batch
- Stop a pack swap when the instance file cannot be read
- Keep a cache that is only busy instead of deleting it
- Skip an instance folder that vanishes while the list is read
- Bound every server-chosen duration before adding it to the clock
- Never write defaults over a settings file that could not be read, and keep the older memory setting when it cannot be moved
- Move the new content file in before the old one is removed
- Refuse switching a jar on while a switched-on jar carries the same mod
- Fix a switched-off jar hiding a chosen dependency from other mods
- Mark the version the instance holds now in its pack versions list
- Hold off renewing the app session after it gave none
- Renew the Minecraft session before the app session when it has run out
- Sign the player out when the stored refresh token is gone at renewal
- Keep the Discord Rich Presence pace across window hide and show
- Share one lookup of a pack's newest version and take it from the first page
- Refuse a second update install while one runs
- Return a typed failure when a folder cannot be opened
- Log a failed self-update as an error and name the folder that would not open
- Hand the installers the stored download count before the window opens

### Security

- Update zod and undici past their advisories

### Internal

- Generate the TypeScript types from the Rust types instead of maintaining them by hand
- Break the installer into a core and per-concern operations
- Use one loader trait for the Fabric and Forge families
- Split the shell's lib.rs by domain and move Site into the content crate

## v0.3.8 (2026-10-21)

### Internal

- After each staging release prune, tell the app which versions remain so it stops offering versions whose files were removed

## v0.3.7 (2026-10-21)

### Added

- Show an Overview page for each modpack with the loader, Minecraft version, and total time played
- Show an "Update available" indicator on the Versions sidebar item and in the status line when another pack's site has a newer version
- Show "Apply to join" to non-members on Createrington packs that need installation, with the button disabled for banned players
- Show a notice explaining that CurseForge needs an API key when the player is not a member and has no key set
- Let every verified Minecraft account into the launcher, keeping the app's verdict as the player's membership (member, not-a-member, banned, unknown)
- Remember the app's last verdict per account in a file so a start with the app unreachable begins from it
- Publish a membership change as a Tauri event so the window updates without a page reload
- Re-check the app's verdict when the window regains focus while the player was turned away
- Count the hours played per instance from the game window appearing to the game ending, and save periodically while the game runs
- Ask a pack's own site for its versions whoever the player is (CurseForge with the player's key, Modrinth always, Createrington only for members the app can reach)

### Changed

- Replace the two-line pack info row with a single summary line and move detailed version text to the Overview

### Fixed

- Open the CurseForge tab in Settings from the CurseForge notice, and explain in the notice body why it is not available
- Open the Launcher tab of Settings when the "Open Settings" button in the CurseForge notice is clicked
- Keep the hinted sidebar rows' tooltip text unchanged when a note is not shown
- Name the update behind the arrow on the Versions row so the tooltip says which version is available
- Say that an update is available next to the Play button when the installed version is not the newest
- Forget the pack state of the instance switched away from so the new instance checks its own state
- Write the hours played in English whatever the locale
- Show the hours played only once a run has been counted, not before any game window appeared
- Send the launcher version and platform headers on the update check so the app can filter by build
- Show a CurseForge project's full picture when it has no thumbnail by falling back to the logo URL
- Treat a blank icon URL from the app as no picture instead of displaying a broken image
- Fix a verdict being lost from the membership file when two arrive together
- Let a pack from another site keep its installed version until the player moves it from the Versions tab, instead of forcing the newest on every install
- Fix a player turned away during a call being signed out instead of staying signed in with the verdict
- Ask the app about a player who is not a member only at the next restore, not at every app call
- Skip CurseForge content updates silently when the player has no access instead of failing the whole check
- Stop a failed prune from failing the release, since the next build prunes again

### Internal

- Update Vite to 8.3.4 for the launch-editor security advisories
- Replace ci-publish.sh, ci-unpublish.sh, and ci-unpublished.sh with a single maven.mjs backed by ci-maven.sh

## v0.3.6 (2026-10-19)

### Added

- Create custom instances by picking a Minecraft version and a mod loader without choosing a modpack
- Show version changelogs on a site pack's versions tab, and make the newest row always install the newest fitting version
- Add a pack versions tab for site-hosted packs listing every version available for the instance's game, with the newest marked
- Install and start Forge instances, with version discovery from Maven metadata and full library and processor support
- Install and start Quilt instances, inferring loader stability from version numbers since Quilt's meta does not mark stable builds
- Install CurseForge modpacks from their zip format, falling back to Modrinth for files the author blocked from third-party downloads
- Search and browse CurseForge modpacks alongside Modrinth ones in the Add Instance dialog
- Fetch content files by their IDs in batch from both Modrinth and CurseForge
- Name modpack versions by the version number the site assigns, not just the display name
- List loader versions per Minecraft version for all four loaders (Fabric, Quilt, Forge, NeoForge) through a single command

### Fixed

- Fix the player head of a 64x32 (legacy) skin showing the back of the head instead of its face
- Draw the hat layer of a 64x32 skin only when its hat area is see-through, matching how Minecraft renders legacy skins
- Open the Library page after a modpack is removed instead of staying on a blank screen
- Keep the open instance visible when another instance is removed or vanishes
- Let a modpack detail panel take over the Add Instance dialog header so browsing feels continuous
- Keep a featured pack's install state accurate while another tab or a detail panel is open
- Show WebP images as mod and resource pack icons
- Keep animated WebP icons still until the row is hovered, matching the GIF behavior
- Start an animated picture from its first frame on every hover instead of resuming mid-animation
- Fit every dialog below the title bar so nothing is hidden behind it
- Make every tile grid follow the window width so tiles never overflow their container
- Prefer a CurseForge project's own Quilt-tagged file over its Fabric file when checking updates for a Quilt instance
- Include Fabric mods in CurseForge and Modrinth search results for Quilt instances, since Quilt loads Fabric mods
- Refuse a Forge installer whose name embeds the Minecraft version, preventing a misidentified loader
- Fix a CurseForge pack zip being mistaken for a Modrinth .mrpack
- Refuse a blocked CurseForge pack zip before its instance is created, instead of cleaning up after
- Name unplaceable files of a CurseForge pack with their project and file info so the manual-download dialog is useful
- Swap the downloaded pack file safely through a .new temporary, and pick up a leftover .new from an interrupted run
- List no Fabric or Quilt loader versions for a Minecraft version that has no yarn or hashed mappings
- Prevent a new custom instance from starting the game before its install finishes

### Internal

- Generalize the Forge module to handle both Forge and NeoForge through a family enum
- Generalize the Fabric module to handle both Fabric and Quilt through a family enum
- Move pack search, details, and version listing from Modrinth-only methods to the ContentSource trait so both sites are supported

## v0.3.5 (2026-10-18)

### Added

- Add an Add Instance dialog to the library, with a Modpacks tab for Modrinth modpacks and an Import tab for local .mrpack files (drag-and-drop or a file picker)
- Keep animated images (GIFs) in content rows still and play them only while the row is hovered
- Install and start Fabric mod loader instances, with full library and profile installation from meta.fabricmc.net
- Create vanilla Minecraft instances (no modpack) for release versions 1.19 and newer, with the Mojang version list cached for one hour
- Install Modrinth modpacks from their .mrpack file, including file environment filtering, client overrides, and safe path validation
- Download an added pack version as a run of its new instance so the modpack is playable immediately after install
- Download storage pack files from the app as the signed-in player using bearer authentication, with session renewal on 401 responses
- Add CI jobs for bundle size, unused code (knip), pnpm dependency auditing, and Rust dependency checks with cargo-deny and cargo-machete
- Add cargo-deny configuration (deny.toml) and knip configuration (knip.json)
- Add a .gitattributes enforcing LF line endings for husky hooks

### Changed

- Move the "Available from Createrington" shelf from the library page into the Add Instance dialog and simplify the library filters to All and Updates

### Removed

- Remove unused ScreenshotsFailure, ServersFailure types and the InstallButton component

### Fixed

- Show each file of a Modrinth modpack with its Modrinth project details (name, icon, author)
- Show the modpack's own icon on its download rows
- Center the name column of a content row that has no linked project
- Disable the install button in the detail view of a pack file that was included by hash and cannot be individually replaced
- Install the pack version the search filters narrowed to and preserve the search results after a failed install
- Clean up unfinished instance additions on startup so an interrupted install does not leave a broken entry in the library
- Refuse mods for an instance without a loader with a clear NoLoader error instead of a confusing failure
- Start an installed Modrinth instance whose original pack file has been deleted from disk
- Keep a switched-off pack file off when an update changes it, and keep the pack file of a Modrinth instance out of the pack's own content list
- Look up content dependencies only for files the user added by hand, not for files that came from the .mrpack
- Handle a pack whose project has been removed from Modrinth without treating it as known
- Add a pack version as the file of its known project so existing content records are reused
- Keep a Fabric library's published hash and accept a repeated library entry only once
- Refuse a redirect response from the app origin only, so redirects from CDNs still work
- Log the sign-out that leaves a download without a session instead of silently dropping it
- Allow the window to load pack icons served from the app's asset host by adding it to the content security policy

### Security

- Bump source-map-js to 1.2.2 to resolve a denial-of-service advisory

### Internal

- Generalize the ContentDetail component to accept a DetailSource strategy so it works for both instance contents and modpack browsing
- Replace the single Origin type with a tagged union of Createrington, Custom, and Modrinth variants carrying source-specific metadata
- Use distinct download host allowlists per context (Storage, ModrinthPack) and enforce a no-redirect policy for authenticated app downloads

## v0.3.4 (2026-10-17)

### Added

- Redesign the library as a single collection with All, Installed, Updates, and Not Installed filter tabs replacing the old Installed/Featured tab split
- Add a grid and list view toggle for the library, with the choice remembered across sessions
- Sort the library by recently played or by name
- Add a "Continue playing" banner at the top of the library showing the most recently played instance with quick play and open buttons
- Add a "Last played" column in the list view and a relative time label on each pack showing when it was last started

### Fixed

- Fix packs served from the sandbox or another origin not downloading because the pack zip was always fetched from CurseForge
- Tell the player a download was refused because its address is not allowed, rather than suggesting they try again
- Record when a game starts and preserve existing instance settings (such as custom memory) when writing the timestamp
- Fix the window frame flashing white on startup
- Refuse a pack zip from an unknown source before requesting it, instead of failing mid-download
- Warn when a pack's zip falls back to CurseForge's CDN because the app did not identify the project

## v0.3.3 (2026-10-16)

### Added

- Add a library page showing all installed modpack instances as cards with icon, name, Minecraft version, loader, and status, with search and alphabetical sorting
- Add a Featured tab to the library listing the app's offered packs with Install and Open buttons
- Add an instance menu to the sidebar head with search (when more than six instances) for switching between instances or opening the library
- Add a Stop button that replaces the play button while a game is running, with a confirmation dialog warning about unsaved progress
- Add a status dot on library cards and sidebar showing whether a game is currently running
- Add an instance icon component with a fallback when the icon cannot load
- Add per-pack instances so each modpack gets its own isolated folder and state
- Add a pack offers endpoint fetching the list of packs the app provides
- Add a game stop command that kills the running process and reports the exit as player-initiated
- Add last-view persistence so the launcher reopens the library or the last instance on next launch
- Expose the Minecraft version and loader kind in the pack state for display on cards and tiles
- Make repair and game launch block each other, preventing file changes while the game runs and vice versa
- Add Tauri commands for listing packs, finding an instance by pack, stopping the game, and getting/setting the last view
- Add a library page variant to the Discord Rich Presence
- Add a typed install-waiting status distinguishing between waiting for another modpack in this launcher and waiting for another launcher entirely

### Fixed

- Keep the Install button busy until the new instance is open, and show a reason when it fails
- Fix a stale pack list appearing in the next session after the player signs out
- Open another instance's overview only once the switch to it has succeeded
- Start an instance from its card only once its own pack state is known
- Fall back to the first instance by name when the currently open one is removed
- Fix a featured pack's tile being activated twice from the keyboard
- Show the tab focus ring again when focus comes from the keyboard
- Close the stop dialog once its game is no longer running
- Say that another modpack is being played next to the blocked repair button
- Give a new channel its default instance also when a different pack is requested first
- Claim the game lock before checking for a repair, and the repair lock before checking for a game
- Count a stop only once the kill signal has been sent
- Leave the modpack out of the Discord presence while the library is open
- Fix the waiting reason of an install not updating in real time

### Internal

- Reorganise the source tree into screens, pages, components, and hooks directories
- Move reusable UI primitives into a components/ui directory
- Extract shared tab components (underline and segment styles) into a single tabs module with centralised keyboard focus ring logic
- Bump @createrington/ui to 0.11.2
- Resolve the @ path alias in vitest so tests run with the new import style
- Annotate instance origin without using it to identify the pack

## v0.3.2 (2026-10-15)

### Added

- Add a Screenshots page in the sidebar with a thumbnail grid of every screenshot taken in the game
- Add a full-size screenshot viewer with arrow-key navigation, copy to clipboard, reveal in file manager, and delete
- Add a content search filter dialog with categories, sort order, Modrinth filters (environment, age, license, open source only) and a live result count
- Add screenshot listing, thumbnail generation, clipboard copy, and trash-based delete for the screenshots of an instance
- Add a content categories endpoint fetching the category tree from the app for a given content kind and site
- Make content search accept filters (categories, sort, environment, age, license, open source) and a result count query
- Address pack endpoints by slug instead of a fixed path, with the slug encoded as a single path component
- Add Tauri commands for listing screenshots, serving full images and thumbnails, copying to clipboard, deleting, revealing, and opening the screenshots folder
- Add custom protocol handlers for screenshot images and thumbnails so the window can display them through the content security policy

### Fixed

- Grow every column on the downloads page with the window width instead of only the name column
- Grow the servers page columns with the window like the contents table
- Overlap player heads on the servers page instead of spacing them apart
- Show the result count only for the search it was counted for, not for a stale query
- Keep each category together with its subcategories in one column in the filter dialog
- Name a missing or withdrawn modpack in the download history instead of leaving it blank
- Name the sort order shown when no explicit sort is picked
- Fix a changelog being requested from the site again on every view instead of once per run
- Send Modrinth no more categories than the limit instead of silently sending them all
- Accept only one plain path component as a screenshot name, rejecting path traversal attempts

### Internal

- Extract shared column-width calculation into a reusable track-widths helper with tests
- Extract date-label formatting into a shared when helper reused by downloads and screenshots

## v0.3.1 (2026-10-12)

### Added

- Add a Servers page to the sidebar listing every server of every installed modpack with its online status, player count, and message of the day rendered with Minecraft formatting
- Search, filter by modpack, star favourite servers, and hide servers you do not want to see on the Servers page
- Add a Join button that launches the game directly into a server through quick play, skipping the title screen on versions that support it
- Add a modpack choice dialog when joining a server that belongs to more than one installed modpack
- Add a Starred tab to the Servers page showing only your favourite servers across all modpacks
- Add server status pinging with DNS SRV resolution, reading the typed port and up to twelve real players from any response shape
- Add a message of the day parser that reads the JSON chat format and its colour, bold, italic, strikethrough, and obfuscated spans
- Add a server list reader with NBT parsing, a depth limit and a size limit for safety, loading the game folder's servers.dat
- Store stars and hidden-server state in SQLite, falling back to memory when the database cannot be opened
- Add server address canonicalization so stars and statuses are kept under a single key regardless of how the address was typed
- Pass the quick play multiplayer launch argument to game versions whose profile declares the feature
- Add Tauri commands for listing servers, checking status, toggling stars, hiding, adding custom servers, and starting the game on a chosen server
- Support data-scheme images in the content security policy so server icons encoded as Base64 can be displayed

### Fixed

- Show a spinner and a shorter status line while the browser sign-in tab is open instead of a static message
- Show a server as offline when its status check fails instead of leaving it in a perpetual checking state
- Fix player heads flickering when the list updates
- Fix a failed status check clearing the server status that was already shown
- Fix the entire server load failing when one modpack's server list file cannot be read
- Fix a session-server error being cached as "no skin"
- Pass the server address to the game start command as a resolved address string
- Fix Discord showing a blank pop-up instead of a tooltip on hover over the images of the Rich Presence

## v0.3.0 (2026-10-11)

### Added

- Open the game folder of a modpack from its Options page so you can browse saves, screenshots, and configs directly
- Keep each channel's files in a dedicated data folder identified by the application ID, so dev, staging, and production builds never share state
- Name instance folders after the modpack (preserving the original casing and Unicode characters) instead of using channel-prefixed slugs
- Make folder names use spaces as separators, number collisions with parentheses, and cap names at 64 characters or 200 bytes for filesystem safety

### Changed

- Stop silently converting old bare game folders without instance metadata, leaving them in place

### Fixed

- Fix a concurrent rename moving an instance folder's files out from under a running download
- Fix folder names exceeding filesystem limits on some platforms by also capping them by byte length

### Internal

- Replace per-channel filename helpers with a single application identifier, making all internal file names channel-agnostic constants
- Share the instance list across installers so folder lookups are consistent
- Pass the channel-specific Tauri config overlay to the staging build so the correct application identifier is compiled in
- Internal cleanup, no behavior change

## v0.2.1 (2026-10-11)

### Added

- Add a Discord Rich Presence toggle to the settings that shows the current page while the launcher is open and the running game while it plays
- Add a downloads page listing all past downloads with their status, failure reason, and a forget action
- Add a manual download dialog for blocked CurseForge files that shows a browser link, checks whether the file already exists locally, and continues the install once it is found
- Add the modpack project icon to the sidebar and instance header, with a fallback to the launcher's own art when the icon does not load
- Delete modpack-owned content files (not just user-added ones) with a persistent removal flag so re-syncing the pack does not restore them
- Store download history in SQLite with schema migration, recording completed, cancelled, and failed downloads
- Add a host allowlist restricting downloads to known CDNs so files are never fetched from an unexpected origin
- Look up a blocked CurseForge file on Modrinth and open the content folder for manual placement
- Name and describe instances from the modpack's published project metadata (name, icon, summary, page link)
- Add Discord Rich Presence via IPC, running from a single background task that recovers a missing or late Discord client
- Add Tauri commands for the Discord presence toggle and download history queries

### Fixed

- Fix two clicks on content actions racing on the same modpack folder
- Show a project installed from the other site as installed in the add content dialog
- Spread table columns over the full width of the window instead of fixed widths
- Refresh the shown instance without taking the window down when the list fails to load
- Close the downloads panel when the title bar area is pressed
- Shorten the update button in the content detail to "Update"
- Round the modpack icon in the download rows
- Fix the page locking while a content switch is flipped
- Describe an instance from one caller at a time to prevent data races
- Name a modpack download after the instance as its on-disk record says
- Keep only what an instance shows of its project and read a stored project leniently
- Fix an install failing on a pack whose project this launcher cannot parse

### Internal

- Wire DISCORD_CLIENT_ID through the staging build environment

## v0.2.0 (2026-10-10)

### Added

- Add sidebar navigation with collapsible rows holding the modpack's Options, Contents, and Versions pages
- Add an Options page replacing the settings sheet, with per-modpack memory allocation
- Add a downloads button and panel to the title bar showing active and completed download progress
- Add a Contents page listing every file in a modpack with source, status, and version columns, with virtualized scrolling for large lists
- Add an Add Content dialog for searching and installing mods, resource packs, and shaders from CurseForge or Modrinth
- Add a content detail dialog showing project description, gallery images in a lightbox, and a versions tab with per-version changelogs
- Add content management controls per row: enable/disable switch, update, remove, and reinstall through a context menu
- Add a content management toggle per modpack that shows or hides the management controls on the Contents page
- Add a CurseForge API key setting so the player can query CurseForge directly instead of through the app
- Add toast notifications when an install, update, repair, or removal finishes, held while the window is not in front
- Add a required update screen that blocks the launcher when the app requires a newer build
- Add a rich text renderer for content descriptions with Markdown-like formatting, tested with vitest
- Add content browsing from CurseForge and Modrinth behind a unified interface with search, detail, versions, and changelog
- Add CurseForge direct queries with the player's own API key stored in the OS keyring, falling back to the app proxy when no key is set
- Add the CurseForge key lifecycle: set (validated before saving), clear, and status (none, set, refused)
- Add content operations: add, switch version, update, and remove content files with full record keeping
- Add file origin tracking recording where every file in an instance came from (CurseForge, Modrinth, CDN, storage, manual)
- Add an inspection cache that remembers what each file reports about itself (mod ID, version) across content listings
- Add an instance model giving every modpack its own on-disk instance with isolated state
- Add file format versioning for the launcher's own files (settings, state, journal) so a newer launcher can read older formats
- Add required update support: every API request sends the launcher version and platform, and the app can refuse outdated builds with HTTP 426
- Add a content management switch per modpack controlling whether file-level management is available
- Add Tauri commands for content search, project detail, file listing, adding, removing, switching, updating, enabling, disabling, and configuring the CurseForge key
- Build, publish, and self-update on Linux with AppImage and .deb packages (Ubuntu 22.04, glibc 2.35 floor)

### Fixed

- Label the release notes buttons Previous and Next instead of arrows
- Size the release notes dialog to the window's height
- Keep the sidebar's button visible during the check-before-play step
- Start the downloads meter fresh for every run
- Give a table's loading rows the same height as its data rows
- Identify files placed by hand using their hash and record them as manually added
- Keep one entry per project when recording matched files
- Sort the contents listing the same way on every platform
- Refuse a journal written by a newer launcher up front and log the refused file
- Keep settings the launcher does not know when a file is written back
- Keep a downgrade, confirm a slug match by mod ID, and place no file before every check passes
- Fix sign-in being lost on logout on Linux by moving from the kernel keyring to Secret Service

### Internal

- Build Linux packages natively on Ubuntu 22.04 with AppImage and .deb targets
- Add a vitest runner with tests for the rich text parser and fix the faults the tests found
- Add CI scripts for publishing and unpublishing Linux packages
- Add a CI test job that runs the frontend test suite

## v0.1.9 (2026-10-04)

### Added

- Explain on the crash notice why the game crashed when its log says so (currently: out of memory)
- Add a Share log button on the crash notice that uploads the log to mclo.gs with personal info masked
- Add a Share log button to the settings panel for uploading the game log outside of a crash
- Add a Repair button on the crash notice so the player can re-check game files without opening settings
- Detect an out-of-memory crash by reading the tail of the game log for known Java heap errors
- Upload the game log to mclo.gs, masking the system user name, folder paths, access tokens, and JWT-shaped strings before anything leaves the machine
- Refuse an install that does not fit on the drive by checking free disk space before downloading (Windows only, skipped elsewhere)
- Report how much space the install needs and how much is free when the drive runs full during an install
- Retry downloads with exponential backoff, respect the server's Retry-After header, and stop retrying permanent refusals (404, 403)
- Keep downloading the rest of a batch when individual files are refused or do not match, collecting up to eight failures before stopping
- Add a Tauri command for sharing the game log and pass the crash cause to the UI alongside the exit code

### Changed

- Shorten progress labels ("Downloading Java" to "Downloading...") and install labels in the versions tab ("Install 1.3.3" to "Install")

### Fixed

- Hide the log folder link and the update offer while the launcher is still loading, unless the update is already installing or failed
- Put "Older" on the left and "Newer" on the right in the release notes navigation
- Fix the modpack's in-game menus being unable to read the installed version by writing the pack's manifest.json into the game folder
- Restore a missing manifest from the pack zip before starting the game, only when it belongs to the installed release
- Warn when a pack's manifest names a different version than the one the app announced

### Internal

- Add a CI job that cross-compiles and lints the Rust code for Windows (x86_64-pc-windows-msvc) with cargo-xwin

## v0.1.8 (2026-10-04)

### Added

- Add a Versions tab to the modpack page with a paginated table of installable releases showing release date, Minecraft version, and mod loader
- Add a changelog dialog for each release displaying which mods were added, updated, or removed, with icons, file-version labels, and links to CurseForge
- Add a Markdown renderer for publisher notes inside the changelog dialog
- Add a release notes dialog to the player menu showing what changed in the launcher, with a badge when notes are unseen after an update
- Add a Cancel button to the action bar during install or update, available until the installed release starts being replaced
- Add a Remove option to the settings panel that deletes the modpack's game folder with all its worlds, settings, and screenshots
- Add an Update button to the action bar when an older release is kept, switching to the newest one
- Add custom tooltips replacing native title hints, appearing on hover and on keyboard focus after Tab
- Add version badges ("installed", "latest") next to the release version on the modpack page and in the changelog dialog
- Add the launcher wordmark to the sign-in and loading screens
- Add a paginated releases API for fetching installable modpack releases with their per-mod changelogs
- Install a named older release of the modpack and keep it from being overwritten by automatic updates
- Remove an installed modpack by deleting its instance folder while keeping the shared runtime (Java, Minecraft, loader)
- Cancel a running install or repair, stopping after the current file and preserving downloaded files for the next run
- Add a release-notes reader that bundles per-channel notes into the binary, tracks which version the player last saw, and flags unseen updates
- Add a web-link validator that allows only HTTPS addresses with visible ASCII characters to be opened in the browser
- Add Tauri commands for releases (list by page, install a named one or the newest, cancel, remove), release notes (read, mark seen) and opening validated web links
- Allow mod icon images from media.forgecdn.net in the content security policy

### Changed

- Combine the two last loading-screen steps into a single progress line

### Fixed

- Fix a kept release not following updates normally after it becomes the newest again
- Fix release notes being marked as seen before they appear on screen

## v0.1.7 (2026-10-04)

### Added

- Add a launcher frame with a custom title bar, minimize/maximize/close buttons, and back/forward navigation arrows
- Add a sidebar showing the modpack with install/update/play status, a settings button, launcher update notification, and a player menu with sign-out
- Add a modpack page with a background image, version info, and an action bar that shows download progress during install or update
- Add a sign-in screen with a backdrop image and a loading bar that tracks each step of the sign-in process
- Add a settings panel with memory slider, repair button, and log folder access
- Add an error boundary that catches rendering failures and shows a recovery screen with the title bar intact
- Add sign-in step tracking that reports which service (Microsoft, Xbox Live, XSTS, Minecraft, profile, membership) is being contacted
- Add a pack state query that checks whether the modpack needs to be installed, updated, or is ready to play without downloading anything
- Add Tauri commands for reading the current sign-in step and querying the pack state
- Add window capabilities for title-bar dragging, minimize, maximize toggle, and close

### Fixed

- Set the smallest window size to 916x605 to fit the new layout and enable frameless mode with shadow

### Internal

- Split the single-file App component into dedicated screens, hooks, and library modules
- Split Xbox authentication into separate user-token and XSTS-token requests for step-by-step progress reporting

## v0.1.6 (2026-10-03)

### Added

- Add a full modpack installation pipeline that downloads and assembles Java, Minecraft, NeoForge, and the modpack without manual steps
- Launch Minecraft from the launcher with session validation, process tracking, and crash detection
- Add a memory allocation setting with system-aware min/max/step limits, persisted per instance
- Add a pack update that re-downloads changed files and a repair that re-verifies every file from scratch
- Add an instance lock so a second launcher waits for the first to finish installing instead of conflicting
- Add API client methods for fetching pack metadata and release data from the app
- Add a Play button that installs the modpack on first click and launches Minecraft, with step-by-step progress and download size
- Add a memory slider that lets the player choose how much RAM the game gets, shown in GB
- Add a Repair link to the launcher footer that re-checks every game file
- Add a crash indicator with a link to the log folder when the game exits abnormally
- Add a "Waiting for another launcher to finish" message when a second instance is installing
- Add Tauri commands for install, repair, install status, game start, game status, memory get, and memory set
- Minimize the launcher window when the game starts and restore it when it exits
- Send structured release notes (type, title, description per change) to the app alongside the plain-text version
- Fail the announce step when the assembled release notes exceed the app's character limit

### Fixed

- Fix the pack becoming unplayable when a release is withdrawn
- Fix two releases mixing files when the app publishes while an install is running
- Fix a broken install from stale NeoForge processor outputs or an unreadable loader name
- Rejoin an install that is already running
- Validate a Java runtime before writing to disk
- Clean up partial downloads on cancellation
- Strip server addresses from debug output
- Return to the sign-in screen with the correct error when a membership, ban, or session expiry is detected during play
- Distinguish a failed token renewal from a fully expired sign-in so the UI can show the right recovery action
- Fix the Java install tests failing on ARM machines where Mojang ships no Java runtime

## v0.1.5 (2026-10-01)

### Added

- Authenticate with the Createrington app after signing in with Microsoft, so only members can use the launcher
- Add an API client crate for the launcher endpoints of the main app (challenge, verify, refresh, logout)
- Add a membership gate that admits known players offline when the app is unreachable, but blocks non-members and banned players immediately
- Bind each app refresh token to the player it belongs to, preventing one player from using another's session
- Detect multiplayer-disabled and multiplayer-banned accounts from Mojang's session join response
- Add a single-instance lock per channel so only one launcher runs at a time, with the second one bringing the first to the foreground
- Write a rotating log file per channel to the app log directory for diagnosing failures
- Add an "Apply to join" button shown when the player is not a Createrington member
- Add a "Try again" button when the app is unreachable, both on the sign-in screen and while signed in
- Add an "Open log folder" link to the launcher footer
- Add a content security policy restricting scripts, styles, fonts, images, and connections to known origins
- Add Tauri commands for opening the membership application page and the log folder
- Add a log plugin with UTC timestamps, 1 MB rotation, and stdout mirroring
- Log panics so crashes appear in the log file

### Changed

- Log update-check failures instead of silently swallowing them
- Update the installer sidebar image with the missing team member

### Fixed

- Pass the full auth failure object to the UI so error-specific actions (apply, retry) can be shown
- Fix the sign-in URL leaking into logs through browser-open error messages

### Internal

- Add a plain `cargo check` step to CI to catch missing non-dev dependencies

## v0.1.4 (2026-09-30)

### Added

- Add the Createrington logo as the app icon, replacing the default Tauri placeholder
- Add custom sidebar and header artwork for the Windows NSIS installer

### Removed

- Remove unused icon formats not needed for Windows-only builds (macOS .icns, UWP Square*.png, StoreLogo.png)

## v0.1.3 (2026-09-30)

### Added

- Add a sign-in screen with a Microsoft button, signed-in state showing the player head and a sign-out link
- Add an update banner that appears when a newer version is available and lets the user install it in place
- Add Microsoft sign-in with PKCE, Xbox Live, XSTS and Minecraft token exchange
- Persist the Microsoft refresh token in the OS credential store, scoped per build channel
- Add session restore on launch and cancellable browser sign-in
- Add an update check against the app API, gated by channel and a compiled-in signing key
- Add Tauri commands for sign-in, sign-out, restore, cancel, update check and update install
- Add an updater plugin wired for passive installs with per-channel signature verification
- Add developer scripts for returning to dev after a merge and syncing after a release
- Add CI helpers for fetching individual secrets, signing installers, verifying signatures and announcing releases to the app

### Fixed

- Crop the player head correctly from legacy 64x32 skins
- Fix the download of a large installer update hitting the five-second check limit
- Fix branch scripts failing the fast-forward when dev has unpushed commits
- Check the signing key before building
- Mask fetched secrets in CI logs
- Report malformed release notes as an announcement failure instead of silently passing

## v0.1.2 (2026-09-29)

### Fixed

- Clear cached build artifacts before building so the installer collected is always the one just built
- Fix the build picking up a stale installer from a previous build by matching the installer filename by version

### Internal

- Remove the test trigger from the staging build workflow

## v0.1.1 (2026-09-29)

### Added

- Add a staging build workflow that cross-compiles the Windows installer and publishes it to the package registry
- Bundle channel-specific release notes into the binary at build time based on LAUNCHER_CHANNEL
- Show the build channel (dev, staging, production) in the launcher version footer

### Internal

- Add a CI pipeline that checks formatting, linting, types, and Rust correctness on every pull request
- Add Prettier, ESLint, and a Husky pre-commit hook for consistent code formatting
- Add a version consistency check script used by the staging build
