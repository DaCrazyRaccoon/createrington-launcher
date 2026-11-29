## v0.5.8 (2026-11-29)

- [fix] Hold the file requests of a CurseForge dependency plan on the heap, so installing or updating a mod no longer overflows the main thread's stack and ends the launcher on Windows without a message
- [fix] Turn content management on for a new custom instance, so mods can be added to it right away; existing instances, copies and imports keep what they had, and turning it off in Options holds
- [fix] Open a context menu (Servers, Library, Skins) at the pointer with the keyboard focus when another one is still open or fading out, instead of at the place of the old menu
- [fix] Hold the page behind an open context menu still on wheel and touch scrolling, so the menu no longer ends up next to another row; a menu too long for the window still scrolls inside itself
- [chore] Deny `clippy::large_futures` in the workspace with a threshold of 40,960 bytes, so a future too large for the main thread's stack fails CI

## v0.5.7 (2026-11-29)

### update

- [security] Download a manual update inside the launcher, after a failed update and for every update of a .deb install: the file is checked against the channel key, saved to the Downloads folder and shown there, where the launcher opened the address from the update answer in the browser; an update that failed its safety check offers no download
- [security] Refuse an update whose file is the package of another system (Windows setup, AppImage, .deb) before it is installed or saved
- [security] Drop the download of an update once it passes the size the app names for it, or 512 MiB when none is named, so an endless download no longer fills the memory
- [add] Add "Update later" to the Updating screen, which stops the download and goes on with the start while the update stays on offer
- [fix] Fail the download of an update that brings nothing for 30 seconds, instead of holding the window for up to ten minutes
- [fix] Refuse to update the launcher while a game runs, and to start a game while the launcher is being replaced, so an update no longer cuts off the backups, the post-exit command and the playtime
- [fix] Keep the sign-in screen's column still when an update fails

### game

- [fix] Keep the launcher, hidden, until the run is over when its window is closed while a game runs, so the world backups, the post-exit command and the last minutes of playtime are no longer lost; the window comes back after a crash
- [fix] Find the game of a launcher that was ended or crashed at the next start: Stop, the playtime, the backups and the post-exit command work for it again, and the worlds of a game that ended meanwhile are backed up
- [fix] Bring a hidden launcher back after a game instead of ending it while a run of an instance, a change of a world or the download of its update is still on
- [fix] Read what a second start of the launcher sends on its own thread within two seconds, so a slow connection no longer delays a later start or a shortcut's game
- [security] Name only the program of a pre-launch, wrapper or post-exit command in the logs, without its arguments or the output of a failed hook

### install

- [security] Refuse a pack that names one of the launcher's own files as Windows opens it under another name (a dot or space at the end, a stream, a short name), refuse device names and colons in pack paths, and keep the player's options.txt and servers.dat in whatever case a pack names them
- [security] Follow an import note only when the launcher could have written it, and leave out a record of added content whose path is no file of a content folder, so neither copies or removes files outside the instance
- [fix] Leave a world the instance already has to the player on update and Repair, and bring in a starter world that is missing as a whole
- [fix] Install an update that turns a folder of the pack into a file, and refuse one whose places the player's files hold before the installed release is touched, naming what to move ("Files in the way" on the Downloads page)
- [fix] Refuse a pack path with an empty name (`config//a.txt`) while planning, so a pack that spells one file twice no longer leaves the instance not installed
- [fix] Keep the files other Forge and NeoForge builds of the same Minecraft version run on in place while a loader installs, and keep the marker of a part that lost files until it is installed again
- [fix] Take the half-copied worlds of an import away when its copy fails, is cancelled or was cut off
- [security] Write downloaded files, processor outputs and records to the disk before they get their names, so a record that outlives a power cut lists files that did

### content

- [security] Install the file a blocked CurseForge file was matched to by its SHA-1 instead of the primary file of its Modrinth version, and refuse an install whose file is no longer the one shown
- [fix] Plan the few dependencies of a CurseForge mod through single file requests, so installing mods no longer uses up the app's batch file limit
- [fix] Resolve the dependencies of a Modrinth listing for the page shown only, with a limit per version and per page
- [security] Read Markdown descriptions in time that grows with their length, so crafted text no longer freezes the window

### saves and schematics

- [fix] Keep a world a restore replaces when the recycle bin does not take it, list it as "(replaced)" and tell the player, where it was hidden and deleted by the next Replace
- [fix] Restore a backup whose world or files have non-Latin or accented names without ending the launcher on Windows (zip 9.2.3)
- [security] Refuse a backup of more than 200,000 entries or one that does not fit on the drive before anything is written, and read no more than 64 MiB of a level.dat
- [fix] Back up and duplicate a world with very deep folders without ending the launcher
- [security] Hold what is built from a schematic to a budget, refuse lists longer than the file, and save a swapped schematic by copying its bytes, so a small file no longer asks for gigabytes of memory
- [security] Draw no strut beam past the 30 blocks a strut reaches and stop building meshes at their limit, so a crafted schematic no longer ends the launcher

### accounts

- [fix] Keep the active account when the browser sign-in of another one finishes while something downloads
- [fix] Keep the sign-in listener up after a request that is not its redirect, and read connections next to each other, so a stray or silent one no longer ends or delays the Microsoft sign-in
- [security] Run a stored sign-in out when it answers for another player, keeping none of its tokens
- [fix] Write the tokens of the Windows vault and the list of accounts to the disk before they get their names, so a power cut no longer costs the sign-in

### servers, skins and desktop

- [security] Keep only the first lines of a server's message, limit icons, names and addresses, list the first 100 servers of an instance and ask eight at a time
- [security] Take at most forty trending skins, check their arms eight at a time, and refuse a file or picture larger than a skin before it is read whole
- [security] Refuse a modpack picture with a side over 4096 pixels for a shortcut, which then shows the launcher's own icon
- [security] Refuse a Discord reply that is no object, which ended the launcher, and end each exchange with Discord after five seconds
- [fix] Show the text of a desktop notification on Linux as it is instead of as markup

### ui

- [refactor] Use icon buttons in Settings and an instance's Options, each named for screen readers, and name the rows after their action
- [add] Ask before deleting the old logs
- [fix] Show the Skins entry in the Library sidebar only, since a skin belongs to the account
- [refactor] Give each action one wording across the window: no dots on progress labels, "Show in folder", "Choose a file", "(edited)", "could not be read", and Remove for entries of the downloads history; deleting a content file says it is deleted for good

### ci

- [fix] Build the Linux packages from the libraries of Ubuntu 22.04, so the AppImage and the .deb start on Ubuntu 22.04 and Debian 12 again, and fail a job whose packages come from another release than its container
- [security] Build a release without the caches a pull request can write, with pinned and checked tools, and log in to Infisical only after they are set up
- [chore] Announce a release with the size of its file, and document the wording of the window in the readme

## v0.5.6 (2026-11-26)

### skins

- [add] Add a Skins page, opened from the sidebar, with a turning model of the worn skin, the player's kept skins, the default skins and the skins trending this week: wear any of them with classic or slim arms, add a skin from a file, name, rename and remove a kept skin, and look up any player's skin by name; changing the skin waits until the game is closed, the game shows the new skin at its next start, and the trending list is kept on disk between starts
- [add] Add a skin editor that paints on the flat sheet or on the model, with pencil, eraser, fill, colour pick, replace a colour everywhere, lighten and darken, mirror, zoom, pixel grid and undo and redo; it shows parts alone or the player taken apart, picks the layer, paints only what is shown, takes parts from another kept or player's skin, lists the skin's most used colours and the ones painted with, keeps the painted skin in place of the one it came from or saves it as a file, and asks before leaving with unsaved paint
- [add] Show "Picking a skin" as the Discord activity while the Skins page is open

### instances

- [add] Duplicate an instance from the Library and its Options page into a new instance with its mods, config and options and, when picked, its worlds with their backups, without downloading anything again, shown as Copying while the copy runs; it is refused while a world of the instance is being changed, and a cancelled or failed copy leaves no instance behind

### install

- [fix] Take a modpack added from a site away inside its run when its download fails or is cancelled, so whatever lists the instances when the run ends no longer finds it

## v0.5.5 (2026-11-25)

### import

- [add] Ask before an import whether to make a new copy or replace the instance the launcher already has of the same modpack, with a pick when there are several; Replace removes the old instance only once the import is installed and copied, and an instance that cannot be removed then (for example while its game runs) is named in a notice next to a finished install
- [fix] Make a new instance for every import that is linked to a modpack, including the Createrington pack, instead of writing another launcher's config, kubejs, options.txt, servers.dat and map data into the launcher's own instance
- [fix] Compare every jar an import finds with the mods the instance carries, so a jar whose name holds a colon no longer ends up as a second copy of a mod

### content

- [fix] Offer no update below the player's release level when the installed file is no longer among a project's newest files, and show the installed version instead
- [fix] Refuse a content change in Rust while content management is off for the instance
- [fix] Give a published hash file that holds no hash one answer for every mod loader, "A download did not match its published hash. Try again."
- [refactor] Ask CurseForge and Modrinth through one rate-limited request loop: both hold off for at most five minutes (Modrinth for up to an hour before), read a Retry-After given as a date and log a site that could not be reached

### ui

- [add] Ask before deleting a screenshot from the screenshot viewer
- [fix] Say in Settings, on the Options page and in the Library when they could not be read, leave out the Settings rows that need what failed, and keep the Library's place while it loads
- [fix] Say on the Contents page when its updates could not be checked, and cut a long notice above the contents off with its full text in a tooltip
- [fix] Tell a list that could not be read in the words Rust gave, on Contents, Saves, Schematics, Screenshots, Servers and Versions
- [fix] Tell the player when Stop, Cancel, the apply page or a link could not be opened, with every link opened through one helper
- [fix] Confirm removing unused game files and clearing the cache with a red button
- [fix] Keep the summary and the file name in the schematic save dialog while it closes, and forget a name typed and cancelled when the world rename dialog opens again
- [fix] Keep a newer pending request, such as a join, when the main screen forgets the one it carried out
- [refactor] Build every confirmation from ConfirmDialog, block a control with a reason through Blocked, load lists through useLoaded, and give sizes, days, counted nouns, loader names and content kinds one formatter each
- [refactor] Move components and hooks with one owner into that page's folder, and share the site search, its result rows and paging, the Versions table and the viewer shell between their pages

### game and servers

- [fix] Show a server name with an emoji as the player typed it, reading servers.dat through the shared reader of Java's modified UTF-8
- [fix] Look for javaw and read the machine's memory off the async runtime, and start the Java that is asked its version like every other command, waiting out a file still open for writing
- [fix] Never offer a shortcut under the name of a Windows device (CON, NUL, COM1), prefixing it with `_` as the instance folder already is
- [remove] Drop the move of the memory setting out of an instance's file: a memory value an old instance file still holds is no longer applied and stays in the file

### errors and logs

- [fix] Name work that never answered Stopped in install, saves, schematics, screenshots and shortcuts, instead of a full disk or a file that could not be read, and log the answer a lost task falls back to
- [fix] Write every failed command into launcher.log with its whole chain of causes, without writing a sign-in failure twice
- [fix] Stop reading an instances folder that could not be read as one without instances, and say what failed in the schematic viewer instead of asking to install the modpack

### core

- [security] Refuse a backslash in every relative path of a pack and a slash in every plain name, on every system
- [security] Count the nesting depth of a structure correctly inside sub-levels, entities and contraptions, so the schematic reader's nesting limit holds there
- [security] Update url to 2.5.9 for RUSTSEC-2026-0592 and cookie to 0.18.3 for RUSTSEC-2026-0594
- [refactor] Keep the reader of the game's tag format in launcher-nbt, the launcher's SQLite stores in one Db wrapper, and the clock, file writes, size walker, name checks and blocking helpers in launcher-core
- [refactor] Keep account tokens behind one Token enum, keep fields a newer launcher wrote in the accounts file instead of the list the window gets, and name every event in one generated enum
- [refactor] Split the install, the download, the content listing and the schematic view into steps, and make what only one crate uses private
- [chore] Test the pages, dialogs, hooks and lib modules of the window, split the crate tests by scenario, and give pnpm perf a fast build profile of its own
- [chore] Share the CI steps of both staging jobs through scripts and actions, and generate only the types the window names

## v0.5.4 (2026-11-18)

- [security] Update rustix to 1.1.6 for RUSTSEC-2026-0486, and typescript-eslint to pick up the fixed minimatch
- [security] Check the downloaded Infisical binary against the hashes of its release, including the macOS archives and Windows on Arm, and pin the workflow actions and cargo-xwin to fixed versions
- [refactor] Replace chrono, now unmaintained (RUSTSEC-2026-0543), with jiff for the times read by saves, screenshots, sign-in, diagnostics and imports, and drop the unused chrono workspace dependency
- [refactor] Build pack paths and query strings directly instead of parsing a placeholder address, still encoding a slug as one path segment
- [refactor] Hand saves, schematics and screenshots the function that discards a deleted file, so the shell passes the recycle bin and tests run the same code path
- [refactor] Narrow items only their own crate uses to `pub(crate)` and keep the shared dependency versions in the workspace manifest
- [chore] Add a test support crate with a scratch folder, a fake site and `until`, move every crate's tests onto it, and take the test-only branches out of the install code that ships
- [chore] Turn on workspace lints for `unwrap`, `expect`, `panic`, undocumented `unsafe` and unreachable `pub`, with a reason on each long argument list and each `unsafe` block
- [chore] Add CI checks for file sizes, commit subjects (also in the commit-msg hook), version files that disagree and crate manifests that name Tauri, and hold the UI import, fetch, native title and class name rules by lint
- [chore] Update trash to 5.4.0

## v0.5.3 (2026-11-15)

### accounts

- [fix] Keep the Xbox, XSTS and Minecraft tokens of a new sign-in only once its refresh token is saved and the account is entered, so a sign-in that fails halfway leaves no tokens behind
- [fix] Clear every kept token of a removed account even when one of them cannot be removed, and report the first failure
- [fix] Keep the stored sign-in when a sign-in is cancelled instead of counting the cancel as a failure that ends it

### game

- [fix] Follow and stop the game that a wrapper command starts, using a process group on Linux and a job object on Windows, so the launcher sees its window and Stop ends it together with the wrapper
- [fix] Look for the game's window off the async runtime and retry the start while a just-written wrapper script is still open for writing
- [fix] Leave a launcher settings file that is not valid in place when the window stores its last view or the launcher only reads it, instead of resetting it
- [fix] Keep the main action, the finished install toast's Play and a removal with the instance they were started for when another instance is opened meanwhile
- [fix] Send a player who has to apply to the apply page from the Library's Continue banner

### content and library

- [fix] Show the fresh contents after a list served from an old cache instead of keeping the stale one
- [fix] Give Add instance each site's own categories, clear the filters when the site changes, and name the default sort CurseForge uses for a modpack search without a text
- [fix] Stop the import step from naming a modpack install for an instance that has none, and name the launcher that was asked when its folders are not known
- [fix] Round memory values in gigabytes to a tenth, including the memory an import shows
- [fix] Keep the version in the title while the older-version alert on Versions fades out

### screenshots, saves and schematics

- [fix] Place a screenshot the game did not name by its local modified time instead of UTC
- [fix] Say why a screenshot could not be deleted or copied, and notice an instance that vanished while Screenshots was open
- [fix] Keep the listed worlds when their sizes cannot be measured
- [fix] Treat a backup as automatic only when its name is the one the launcher gives a backup of that world, so a player's own backup of a world whose folder ends in .auto is no longer pruned
- [fix] Remove the file of a schematic import that fails halfway
- [fix] Stop the schematic viewer's keyboard shortcuts while one of its own dialogs is open
- [fix] Write a schematic, thumbnail or block that fails to draw into launcher.log
- [fix] Clear the thumbnails of screenshots and schematics with the cache, and count them in the cache size

### ui

- [remove] Drop the update tooltips from the sidebar's Versions and Contents entries, keeping the update count for screen readers

## v0.5.2 (2026-11-12)

### schematics

- [add] Draw the beams between the struts of Create: More Girder and Bits 'n Bobs, cut at the face a strut hangs on and with a slight sag on Bits 'n Bobs cables, and count each More Girder strut's share of its beams in the materials list
- [add] Draw the end brackets of lying girders, stacked More Girder beam poles, the shaft inside a girder around a shaft, and the brackets that hold shafts, cogwheels and pipes
- [add] Paint More Girder's copycat girders, struts and brackets with the textures of the block they copy
- [fix] Count More Girder blocks the way the schematicannon does: a girder around a shaft asks for the shaft and the girder, a copycat also asks for the block it copies, and a held shaft, cogwheel or pipe asks for its bracket
- [refactor] Build chunk meshes from per-block templates cached by culled sides and keep them across animations, so a schematic opens faster and an animation no longer rebuilds every chunk
- [fix] Free the chunk buffers, texture atlas, floor and outline lines and shader programs of a closed schematic instead of keeping them on the GPU until the viewer closes

## v0.5.1 (2026-11-11)

### accounts

- [add] Stay signed in and play while Microsoft cannot be reached, starting the game with the last Minecraft token while it lasts and retrying the sign-in every minute and when the network returns
- [add] Keep every token of the sign-in chain with its lifetime and renew only the ones that ran out, falling back to a full Microsoft sign-in when a kept token is refused
- [fix] Keep sign-in tokens of any length on Windows by storing them in DPAPI protected files instead of Credential Manager, which refused long refresh tokens

### install

- [add] Resume an interrupted download with a range request instead of starting over, still verifying the whole file against its SHA-1
- [fix] Keep the step and progress of an install, update, repair or content install when it ends instead of dropping to "Preparing..." at 0%

### schematics

- [add] Draw and count the sub-levels of a schematic saved with Sable, placed and turned as they were saved
- [add] Draw and count the entities of a schematic, including the blocks a contraption carries
- [fix] Count a schematic's materials the way the schematicannon does, with copycats, layered blocks, double slabs, door and bed halves and wall blocks counted as the items they take
- [fix] List every state of a block under the item it asks for and count the crops of Farmer's Delight as their seeds
- [fix] Swap any block from the materials list, asking which block to swap on a row that stands for several, and list the blocks the schematicannon skips under their own heading
- [remove] Remove the footer about blocks that are not drawn from the materials list

### diagnostics

- [add] Keep five launcher logs of 5 MB each and add a Verbose logging switch in Troubleshooting
- [add] Put the whole bug report in the diagnostic info (system, instances, masked settings and the end of the launcher and game logs) and save it as a file
- [add] Tell the player on the next start that the launcher crashed, with a button that opens Troubleshooting
- [fix] Write failures of the window itself into the launcher log
- [chore] Write the startup timings to the log on every start and add `pnpm perf` with a performance baseline

### ui

- [add] Announce install, update and sign-in progress and failures to screen readers, and mark loading lists as busy
- [add] Draw only the rows and tiles near the window in the Contents and Downloads tables and the screenshot and schematic grids, and load only the thumbnails that stay in view
- [fix] Offer the installer link and name the cause when the launcher cannot update itself, instead of leaving Retry as the only way out
- [fix] Show why the instances could not be read, with a retry and a button that opens the data folder
- [fix] Keep a settings file that holds nothing valid as `.broken` and tell the player once
- [refactor] Follow the status of installs, downloads, the game, the sign-in and launcher updates through events instead of asking on a timer
- [refactor] Split the largest frontend and crate files and rename helpers so a name says what it answers

### security

- [security] Stop the window from opening addresses through the opener plugin
- [security] Bundle the patched SQLite through rusqlite 0.41 and move off yanked crates

### chore

- [chore] Refuse comments in UI code, doc comments on private items and em dashes with lint checks
- [chore] Add component tests over a mocked Tauri backend for the main action, the gate and the dialogs
- [chore] Check every text file out with LF line endings and write only the generated types that changed
- [chore] Raise the entry bundle budget to 1000 kB and bring the readme and architecture overview up to date

## v0.5.0 (2026-11-08)

### settings

- [add] Open Settings in a window with a section sidebar, a search that jumps to and highlights the row it finds, and a footer with the launcher version and channel
- [add] Hold changes in Settings and on an instance's Options page until they are saved from a Save and Revert bar, checking every change before one write and refusing to leave with unsaved changes
- [add] Set memory, the Java runtime, Java arguments and environment variables as launcher-wide defaults that each instance follows unless it switches a row to Custom
- [add] Set the game window size and fullscreen launcher-wide with an override per instance, and choose whether the launcher stays open, minimises or closes while the game runs and whether it comes back when the game closes
- [add] Run a pre-launch command, a wrapper and a post-exit command around every game start, with the instance's name, folder and Java passed as variables and an override per instance
- [add] Back up the worlds played once the game closes, keeping the last few automatic backups, with an override per instance and a marker on the Saves page
- [add] Add a Content section with the release level that counts as an update, the site Add content and Add instance open on, which sources they offer, and an update check as soon as an instance opens
- [add] Add an Appearance section with dark, light, OLED black and system themes shown as preview cards, an interface scale, reduced motion and a switch for the system window frame
- [add] Add Preferences for the start page and for which sidebar entries show
- [add] Add an Updates and notifications section with automatic launcher updates installed on the start screen, a switch for the release notes after an update, and a switch per notice (finished and failed installs, available updates, game crashes) that also reaches the desktop while the window is in the background
- [add] Move Discord Rich Presence and the CurseForge API key into an Integrations section, with separate switches for showing the instance and the server on Discord; the server stays off until turned on and asks first
- [add] Add a Storage section with a usage breakdown per instance and per shared folder, parallel downloads, and actions that free unused game files, old logs and the cache
- [add] Add a Troubleshooting section to open the log and data folders, clear the cache, copy diagnostic info, share the launcher log, reinstall Java and reset all settings

### accounts

- [add] Sign in with several Microsoft accounts, switch between them from the player menu and sign out of each one from Settings, moving the existing sign-in over at the first start

### ui

- [fix] Keep the update arrow on the Contents entry after leaving the Contents page while the instance stays open
- [fix] Ask before discarding swapped blocks with Revert in the schematic viewer, not only when leaving it
- [fix] Draw tooltip text above the arrow so descenders are no longer cut off
- [fix] Mark every destructive action in red
- [fix] Say "instance" for the player's copy (its worlds, content, options and removal) and keep "modpack" for what is downloaded
- [refactor] Call the staging channel "preview" on the start screen and in Settings
- [refactor] Draw rows, list rows, search fields, pills, dialog bands, toasts, empty and failed states through shared components and colour tokens

### chore

- [chore] Refuse raw colours in the UI with a lint rule
- [chore] Update @createrington/ui to 0.14.2

## v0.4.9 (2026-11-02)

- [fix] Ask for confirmation before deleting a schematic, showing its name in a dialog that sends it to the recycle bin

## v0.4.8 (2026-11-02)

- [add] Create desktop shortcuts that start a modpack, join a server, or open a singleplayer world without showing the launcher
- [add] Right-click context menus on the library, servers, and saves pages for quick actions and shortcut creation
- [add] Block browser-native keys and the context menu in production builds, matching physical key codes so it works on non-Latin layouts
- [add] Show the launcher window with a message when a shortcut cannot start because the modpack is missing or another game is running
- [add] Fall back to the launcher icon for Linux shortcuts when the modpack has none, and clean up shortcut icons when a modpack is removed
- [add] Require the folder token before a second launcher instance can hand over launch arguments
- [fix] Wrap long toast messages instead of cutting them off at the edge
- [fix] Fit the servers and versions tables within the smallest window size

## v0.4.7 (2026-11-01)

### schematics

- [add] Animate schematics in the viewer with a playback bar that steps through layers and explodes the build apart
- [add] Colour the sunlight through a day cycle, warm and dim at the horizon and white at noon
- [add] Record the viewer as a video and save it to the Videos folder
- [add] Swap a schematic's blocks from the materials list, replacing one material with another while keeping block properties
- [add] Save a modified schematic over its file or as a new one
- [add] Draw Create and Steam 'n' Rails train bogeys in the schematic viewer
- [add] Draw Create: Blocks & Bogies bogeys with their assembly styles
- [add] Draw blocks whose own model is an OBJ (such as Steam 'n' Rails boilers)
- [add] Draw the flaps Create hangs over funnels and belt tunnels
- [add] Draw Create belts and Frogports with their casings and dye colours
- [add] Draw copycat bytes, corner slices, vertical half layers, and Rails copycat headstocks
- [add] Draw a block entity's item model when it holds the parts its mod draws in code
- [add] Always ghost the other blocks around a selection instead of a separate x-ray toggle
- [fix] Draw the water of waterlogged blocks behind the block in the translucent pass
- [fix] Keep the water of a waterlogged block that draws nothing of its own
- [fix] Count lava as dry when culling water around waterlogged blocks
- [fix] Build OBJ meshes only for palette blocks, not copycat materials
- [fix] Pick a blockstate's models the way deepslate picks them
- [fix] Swap a multipart block's model for its item only when one unconditional part names it
- [fix] Keep a copycat's own block model out of the schematic so only the copy is drawn
- [fix] Leave blocks that are already a swap's target out of a family swap
- [fix] Swap the family the picker names, and only for a block of the same kind
- [fix] Refuse a Windows device name such as nul for a new schematic file name
- [fix] Sync an overwritten schematic to disk before it replaces the file
- [fix] Face a frogport the way it was placed when its target cannot be read
- [fix] Read a tunnel's flaps list at the depth of the other block data lists
- [fix] Cap the mesh data and leave out a mesh that would exceed it
- [fix] Size another mod's bogey by the words of its path only
- [fix] Build meshes only for the models a part draws
- [fix] Open a schematic without its bogey parts when the mesh data cannot be read

### ui

- [add] Clear the picked material with a right-click in Pick mode
- [add] Show a keyboard shortcut as a key cap in its tooltip
- [fix] Centre a tooltip's key cap on its line and keep the tooltip as tall as a plain one
- [fix] Draw every viewer control like the camera tabs, rounded with the same hover and active state
- [fix] Let every layer land before the next starts so a layer step cuts cleanly
- [fix] Build the usual meshes again when the timeline is scrubbed to its end
- [fix] Draw the exploded view exactly whole at both ends of its timeline
- [fix] Keep the playback position out of React state so a frame redraws only the track
- [fix] Give the view buttons the tabs' rounded active state and centre the keys

### screenshots

- [add] Save a recorded video to the Videos folder and show it there
- [fix] Send a recorded video to the launcher as raw bytes with its name in a header

### chore

- [chore] Move CI jobs to Oracle runners

## v0.4.6 (2026-11-01)

- [fix] Suppress the webview's default context menu on the schematic viewer so right-click does not open the browser image menu over the canvas

## v0.4.5 (2026-10-31)

### schematics

- [add] Show an instance's schematics in a new Schematics section with a 3D viewer that renders blocks from the instance's jars
- [add] Orbit, fly, and walk through a schematic with smooth camera controls and keyboard shortcuts
- [add] Light schematics with a sun, smooth block lighting, and cast shadows
- [add] Inspect blocks by clicking, highlight all blocks of a material, and toggle an x-ray mode to see through walls
- [add] Capture the current view as a screenshot and save it to the instance's screenshots folder
- [add] Drag and pick tools, layer controls, and a control bar with icon modes for the schematic viewer
- [add] Draw copycat blocks from the block they copy so decorated schematics render correctly
- [add] Keep schematic thumbnails on disk and serve them by URL through the atlas

### ui

- [add] Show a "Show" action on the capture toast that navigates to the Screenshots page
- [fix] Show the grabbing cursor while the middle button drags in Pick mode
- [fix] Draw a thumbnail only once when the list changes while a draw is in progress
- [fix] Keep the atlas object URL alive for as long as its view needs it
- [fix] Raise the toast z-index above schematic viewers so toasts are not hidden behind the canvas

### screenshots

- [add] Save a picture the window drew (such as a schematic capture) into the screenshots folder with a timestamped name
- [fix] Clean a capture's file name instead of refusing characters the file system does not allow

### install

- [fix] Stop cutting a download whose body is smaller than the pace window when it arrives after a wait
- [fix] Let installer and forge processor tests fail with the run's own error instead of a race-dependent timeout

### chore

- [chore] Budget the entry chunk and each lazy chunk separately instead of one combined JavaScript limit

## v0.4.4 (2026-10-28)

### install

- [fix] Count the modpack zip download into the install progress instead of downloading it with no visible progress
- [fix] Show the loader installer download as its own step with a progress bar instead of stalling visibly while it fetches
- [fix] Count the loader's post-download processors as files in the progress bar so testers can see each one complete
- [fix] Show a "Preparing" step with download figures while the launcher plans what the game needs, instead of jumping straight to a percentage
- [fix] Show the installed version immediately after a run finishes instead of waiting for a round-trip to the app, then check in the background

### import

- [fix] Recognise a Createrington modpack imported into the CurseForge app from its zip file, even when the instance has no linked project

### ui

- [add] Put the Contents section first on the Options page, above the Game section

## v0.4.3 (2026-10-27)

- [fix] Let players join a server the launcher cannot ping instead of disabling the Join button when the server appears offline

## v0.4.2 (2026-10-26)

- [add] Import mods, resource packs, and shaders from local .jar and .zip files via a new Import tab in the Add Content dialog, with drag-and-drop onto the window and a file picker
- [add] Identify imported files by hash against Modrinth and CurseForge, showing the matched project name, version, and whether the file replaces an existing entry or is already installed
- [add] Clean up shared game files (Java runtimes, Minecraft versions, loader libraries) that no installed instance uses anymore, running automatically after every install, update, or removal
- [fix] Re-plan imported files after a partial add failure so the file list stays accurate for the next attempt
- [fix] Replace an existing content entry by file name during import before a second copy of the same mod is added
- [fix] Skip loose files among the instance folders and exclude newly created instances when tidying the shared folder
- [refactor] Match file hashes independently of the content listing entries when identifying content
- [chore] Raise the JavaScript bundle size budget to 1000 kB

## v0.4.1 (2026-10-26)

- [fix] Cross-fade between pages and instances instead of briefly going blank, and fade images in as they load
- [fix] Prevent truncated text from clipping the bottom of letters like g, p, and y across the sidebar, downloads bar, toasts, and modpack lists
- [fix] Show the Createrington wordmark on the continue banner only for Createrington's own pack, falling back to an icon and name for third-party packs
- [fix] Keep the capital M in "Minecraft" in the Java runtime description on the options page
- [fix] Fall back to a placeholder icon when a world or server icon fails to load instead of showing a broken image
- [fix] Reserve the correct aspect ratio for the pack wordmark on the overview page to prevent layout shift while loading
- [fix] Wait for play times before rendering the library list so the sort order and continue banner are correct from the start
- [chore] Upgrade the zip crate from 8 to 9 and remove the security advisory exceptions that the upgrade resolves

## v0.4.0 (2026-10-26)

### ui

- [add] Import instances from the CurseForge app, Modrinth App, or Prism Launcher via a new Import tab with a launcher sidebar, instance list, and per-category content picker
- [add] Saves page listing every world in an instance with its icon, name, game mode, version, play time, and size, plus backup, duplicate, rename, delete, seed copy, and open-folder actions
- [add] Backups tab on the saves page with per-world filtering by folder name, restore as copy or replace, and delete to recycle bin
- [add] Play a world directly from the saves page using QuickPlay, with an "In game" badge on the active world and retry on failure
- [add] Search worlds and backups by name or folder
- [add] Java runtime picker, extra JVM arguments, and environment variables per modpack on the Options page, each with an on/off toggle and a reset-to-defaults button
- [add] Crash notice names the specific refused JVM flag and offers a "Turn off arguments" button
- [add] Discord Rich Presence shows "Looking at worlds" on the saves page
- [add] Show file count alongside download size on the progress bar during installs, imports, and repairs

### core

- [add] Scan the CurseForge app, Modrinth App, and Prism Launcher for their instances, reading each app's database or config to list worlds, mods, settings, and other content with item counts and sizes; find the CurseForge app's instances even when the player moved their Minecraft folder, and read the Modrinth App through its write-ahead log while it is running
- [add] Copy selected categories (worlds, options, servers, screenshots, resource packs, shaders, configs, schematics, KubeJS scripts, mods, memory, other files) from another launcher into a new Createrington instance, staging each file under a temporary name until fully written
- [add] Smart mod filtering for CurseForge imports: carry only player-added jars when the source tracks which mods belong to the modpack
- [add] World management crate with level.dat parsing, backup creation as timestamped zips, restore, duplicate, rename within 32 characters, and delete to recycle bin
- [add] World icon serving through a custom "world://" protocol with caching
- [add] Java probing that detects version and vendor from a chosen binary, preferring javaw on Windows
- [add] JVM argument validation rejecting conflicts with launcher-managed flags and unclosed quotes, naming the specific refused flag and blaming custom arguments only when they are turned on
- [add] Secret-value masking in the game startup log for system properties whose name contains secret, token, password, key, or auth

### shell

- [add] Tauri commands for scanning other launchers, starting an import, listing worlds, backing up, restoring, duplicating, renaming, deleting worlds, and copying seeds
- [add] Tauri commands for reading and writing JVM settings per modpack
- [add] World lock preventing an import into an instance whose previous import has not finished
- [refactor] Take the session lock name from the install crate instead of duplicating it

## v0.3.9 (2026-10-25)

### ui

- [add] Configurable number of parallel downloads in Settings
- [fix] Debounce content search: wait for a typing pause and at least two characters before searching, and cache recent results for a few minutes
- [fix] Show a toast when a folder cannot be opened, and show toasts on every screen
- [fix] Start the update install only once per click burst and show a running install the shell already owns
- [fix] Show the stored download count again when a change could not be saved
- [fix] Do not start the game when the pre-Play check failed
- [fix] Count the retry wait from the moment it changes
- [fix] Show the message of a typed update failure

### core

- [add] NeoForge support for Minecraft 1.20.1
- [add] Cache search results per site for a few minutes so repeated queries skip the network
- [fix] Set the executable bit on a Java runtime installed on Linux
- [fix] Extract pack overrides to disk instead of buffering them in memory
- [fix] Refuse a game start while any installer run holds the instance or a repair is running
- [fix] Retry a hash mismatch once instead of three times like a network fault
- [fix] Honour the app's rate limit and recognise HTTP 426 by status
- [fix] Remember the newest release per pack and re-check on window focus and before Play
- [fix] Cut a download whose body stops keeping pace instead of hanging
- [fix] Read the listed files of a dependency level in one request instead of one per file
- [fix] Resolve Modrinth dependencies named by version in one batch
- [fix] Ask the app while CurseForge holds the player's key off, keeping its error when the app cannot answer
- [fix] Hand the listed offer to the instance command when installing from Featured
- [fix] Check for aged pack projects once a day per instance instead of per file batch
- [fix] Stop a pack swap when the instance file cannot be read
- [fix] Keep a cache that is only busy instead of deleting it
- [fix] Skip an instance folder that vanishes while the list is read
- [fix] Bound every server-chosen duration before adding it to the clock
- [fix] Never write defaults over a settings file that could not be read, and keep the older memory setting when it cannot be moved
- [fix] Move the new content file in before the old one is removed
- [fix] Refuse switching a jar on while a switched-on jar carries the same mod
- [fix] A switched-off jar no longer hides a chosen dependency from other mods
- [fix] Mark the version the instance holds now in its pack versions list
- [fix] Hold off renewing the app session after it gave none
- [fix] Renew the Minecraft session before the app session when it has run out
- [fix] Sign the player out when the stored refresh token is gone at renewal
- [fix] Keep the Discord Rich Presence pace across window hide and show
- [fix] Share one lookup of a pack's newest version and take it from the first page

### shell

- [fix] Refuse a second update install while one runs
- [fix] Return a typed failure when a folder cannot be opened
- [fix] Log a failed self-update as an error and name the folder that would not open
- [fix] Hand the installers the stored download count before the window opens

### chore

- [refactor] Generate the TypeScript types from the Rust types instead of maintaining them by hand
- [refactor] Break the installer into a core and per-concern operations
- [refactor] One loader trait for the Fabric and Forge families
- [refactor] Split the shell's lib.rs by domain and move Site into the content crate
- [security] Update zod and undici past their advisories
- [chore] Update tokio to 1.54.1
- [chore] Run the Rust CI jobs on Hetzner with the runner's persistent caches

## v0.3.8 (2026-10-21)

- [chore] After each staging release prune, tell the app which versions remain on the bucket so it stops offering versions whose files were removed

## v0.3.7 (2026-10-21)

### ui

- [add] Show an Overview page for each modpack with the loader, Minecraft version, and total time played
- [add] Show an "Update available" indicator on the Versions sidebar item and in the status line when another pack's site has a newer version
- [add] Non-members see "Apply to join" on Createrington packs that need installation, and banned players see the button disabled
- [add] Show a notice explaining that CurseForge needs an API key when the player is not a member and has no key set
- [fix] Open the CurseForge tab in Settings from the CurseForge notice, and explain in the notice body why it is not available
- [fix] Open the Launcher tab of Settings when the "Open Settings" button in the CurseForge notice is clicked
- [fix] Keep the hinted sidebar rows' tooltip text unchanged when a note is not shown
- [fix] Name the update behind the arrow on the Versions row so the tooltip says which version is available
- [fix] Say that an update is available next to the Play button when the installed version is not the newest
- [fix] Forget the pack state of the instance switched away from so the new instance checks its own state
- [fix] Write the hours played in English whatever the locale by using a fixed number formatter
- [fix] Show the hours played only once a run has been counted, not before any game window appeared
- [refactor] Replace the two-line pack info row with a single summary line and move detailed version text to the Overview

### core

- [add] Let every verified Minecraft account into the launcher, keeping the app's verdict as the player's membership (member, not-a-member, banned, unknown)
- [add] Remember the app's last verdict per account in a file so a start with the app unreachable begins from it
- [add] Publish a membership change as a Tauri event so the window updates without a page reload
- [add] Re-check the app's verdict when the window regains focus while the player was turned away
- [add] Count the hours played per instance from the game window appearing to the game ending, and save periodically while the game runs
- [add] Ask a pack's own site for its versions whoever the player is (CurseForge with the player's key, Modrinth always, Createrington only for members the app can reach)
- [fix] Send the launcher version and platform headers on the update check so the app can filter by build
- [fix] Show a CurseForge project's full picture when it has no thumbnail by falling back to the logo URL
- [fix] Treat a blank icon URL from the app as no picture instead of displaying a broken image
- [fix] Write the membership file under a lock so two verdicts arriving together cannot lose each other
- [fix] Let a pack from another site keep its installed version until the player moves it from the Versions tab, instead of forcing the newest on every install
- [fix] A player turned away during a call stays signed in with the verdict instead of being signed out
- [fix] A player who is not a member is not asked about at every app call, only at the next restore
- [fix] CurseForge content updates silently skip when the player has no access instead of failing the whole check
- [chore] Update Vite to 8.3.4 for the launch-editor security advisories

### ci

- [refactor] Publish staging builds to a maven bucket on Cloudflare R2 instead of the Gitea package registry, with credentials scoped to the publishing step through Infisical
- [add] After each release, prune all staging versions on maven except the newest five and the ones the app currently offers to testers
- [fix] A failed prune does not fail the release, the next build prunes again
- [chore] Replace ci-publish.sh, ci-unpublish.sh, and ci-unpublished.sh with a single maven.mjs backed by ci-maven.sh

## v0.3.6 (2026-10-19)

### ui

- [add] Create custom instances by picking a Minecraft version and a mod loader without choosing a modpack
- [add] Show version changelogs on a site pack's versions tab, and make the newest row always install the newest fitting version
- [add] Pack versions tab for site-hosted packs listing every version available for the instance's game, with the newest marked
- [fix] Crop the player head by pixels so a 64x32 (legacy) skin shows its face instead of the back of the head
- [fix] Draw the hat layer of a 64x32 skin only when its hat area is see-through, matching how Minecraft renders legacy skins
- [fix] Open the Library page after a modpack is removed instead of staying on a blank screen
- [fix] Keep the open instance visible when another instance is removed or vanishes
- [fix] Let a modpack detail panel take over the Add Instance dialog header so browsing feels continuous
- [fix] Keep a featured pack's install state accurate while another tab or a detail panel is open
- [fix] Show WebP images as mod and resource pack icons
- [fix] Keep animated WebP icons still until the row is hovered, matching the GIF behavior
- [fix] Start an animated picture from its first frame on every hover instead of resuming mid-animation
- [fix] Fit every dialog below the title bar so nothing is hidden behind it
- [fix] Make every tile grid follow the window width so tiles never overflow their container
- [chore] Test that a tile grid never overflows and that animated pictures are identified by their address

### core

- [add] Install and start Forge instances, with version discovery from Maven metadata and full library and processor support
- [add] Install and start Quilt instances, inferring loader stability from version numbers since Quilt's meta does not mark stable builds
- [add] Install CurseForge modpacks from their zip format, resolving files by ID in batches and falling back to Modrinth for files the author blocked from third-party downloads
- [add] Search and browse CurseForge modpacks alongside Modrinth ones in the Add Instance dialog
- [add] Fetch content files by their IDs in batch from both Modrinth and CurseForge
- [add] Name modpack versions by the version number the site assigns, not just the display name
- [add] List loader versions per Minecraft version for all four loaders (Fabric, Quilt, Forge, NeoForge) through a single command
- [fix] Prefer a CurseForge project's own Quilt-tagged file over its Fabric file when checking updates for a Quilt instance
- [fix] Include Fabric mods in CurseForge and Modrinth search results for Quilt instances, since Quilt loads Fabric mods
- [fix] Refuse a Forge installer whose name embeds the Minecraft version, preventing a misidentified loader
- [fix] Tell a pack file's format apart by its internal entries so a CurseForge zip is not mistaken for a Modrinth .mrpack
- [fix] Refuse a blocked CurseForge pack zip before its instance is created, instead of cleaning up after
- [fix] Name unplaceable files of a CurseForge pack with their project and file info so the manual-download dialog is useful
- [fix] Swap the downloaded pack file safely through a .new temporary, and pick up a leftover .new from an interrupted run
- [fix] List no Fabric or Quilt loader versions for a Minecraft version that has no yarn or hashed mappings
- [fix] Prevent a new custom instance from starting the game before its install finishes
- [refactor] Generalize the Forge module to handle both Forge and NeoForge through a family enum
- [refactor] Generalize the Fabric module to handle both Fabric and Quilt through a family enum
- [refactor] Move pack search, details, and version listing from Modrinth-only methods to the ContentSource trait so both sites are supported
- [chore] Test CurseForge pack installation, import, update, blocked-file fallback to Modrinth, and Forge and Quilt installer flows

## v0.3.5 (2026-10-18)

### ui

- [add] Add Instance dialog in the library with a Modpacks tab for browsing and installing Modrinth modpacks and a file Import tab for importing local .mrpack files via drag-and-drop or a file picker
- [add] Still animated images (GIFs) in content rows and play them only while the row is hovered
- [fix] Show each file of a Modrinth modpack with its Modrinth project details (name, icon, author) by matching files by their SHA-1 hash
- [fix] Show the modpack's own icon on its download rows instead of threading a pack icon prop through the component tree
- [fix] Center the name column of a content row that has no linked project
- [fix] Disable the install button in the detail view of a pack file that was included by hash and cannot be individually replaced
- [fix] Install the pack version the search filters narrowed to and preserve the search results after a failed install
- [refactor] Generalize the ContentDetail component to accept a DetailSource strategy so it works for both instance contents and modpack browsing
- [refactor] Move the "Available from Createrington" shelf from the library page into the Add Instance dialog and simplify the library filters to All and Updates
- [remove] Remove unused ScreenshotsFailure, ServersFailure types and the InstallButton component

### core

- [add] Install and start Fabric mod loader instances, with full library and profile installation from meta.fabricmc.net
- [add] Create vanilla Minecraft instances (no modpack) for release versions 1.19 and newer, with the Mojang version list cached for one hour
- [add] Install Modrinth modpacks from their .mrpack file, including file environment filtering, client overrides, and safe path validation
- [add] Download an added pack version as a run of its new instance so the modpack is playable immediately after install
- [add] Download storage pack files from the app as the signed-in player using bearer authentication, with session renewal on 401 responses
- [fix] Clean up unfinished instance additions on startup so an interrupted install does not leave a broken entry in the library
- [fix] Refuse mods for an instance without a loader with a clear NoLoader error instead of a confusing failure
- [fix] Start an installed Modrinth instance whose original pack file has been deleted from disk
- [fix] Keep a switched-off pack file off when an update changes it, and keep the pack file of a Modrinth instance out of the pack's own content list
- [fix] Look up content dependencies only for files the user added by hand, not for files that came from the .mrpack
- [fix] Handle a pack whose project has been removed from Modrinth without treating it as known
- [fix] Add a pack version as the file of its known project so existing content records are reused
- [fix] Keep a Fabric library's published hash and accept a repeated library entry only once
- [fix] Refuse a redirect response from the app origin only, so redirects from CDNs still work
- [fix] Log the sign-out that leaves a download without a session instead of silently dropping it
- [refactor] Replace the single Origin type with a tagged union of Createrington, Custom, and Modrinth variants carrying source-specific metadata
- [refactor] Use distinct download host allowlists per context (Storage, ModrinthPack) and enforce a no-redirect policy for authenticated app downloads

### shell

- [fix] Allow the window to load pack icons served from the app's asset host by adding it to the content security policy

### chore

- [add] CI jobs for bundle size checking, unused code detection with knip, pnpm dependency auditing, and Rust dependency checking with cargo-deny and cargo-machete
- [add] cargo-deny configuration (deny.toml) and knip configuration (knip.json)
- [add] .gitattributes enforcing LF line endings for husky hooks
- [security] Lift source-map-js to 1.2.2 to resolve a denial-of-service advisory

## v0.3.4 (2026-10-17)

### ui

- [add] Redesign the library as a single collection with All, Installed, Updates, and Not Installed filter tabs replacing the old Installed/Featured tab split
- [add] Grid and list view toggle for the library, with the choice remembered across sessions
- [add] Sort the library by recently played or by name
- [add] "Continue playing" banner at the top of the library showing the most recently played instance with quick play and open buttons
- [add] "Last played" column in the list view and a relative time label on each pack showing when it was last started

### core

- [fix] Fetch the pack zip from the host its source specifies instead of always assuming CurseForge, so packs served from the sandbox or another origin download correctly
- [fix] Tell the player a download was refused because its address is not allowed, rather than suggesting they try again
- [fix] Record when a game starts and preserve existing instance settings (such as custom memory) when writing the timestamp
- [fix] Paint the window in the launcher's background colour before the page loads so the frame does not flash white on startup

### install

- [fix] Refuse a pack zip from an unknown source before requesting it, instead of failing mid-download
- [fix] Warn when a pack's zip falls back to CurseForge's CDN because the app did not identify the project

## v0.3.3 (2026-10-16)

### ui

- [add] Library page showing all installed modpack instances as cards with icon, name, Minecraft version, loader, and status, with search and alphabetical sorting
- [add] Featured tab in the library listing the app's offered packs with Install and Open buttons
- [add] Instance menu in the sidebar head with search (when more than six instances) for switching between instances or opening the library
- [add] Stop button that replaces the play button while a game is running, with a confirmation dialog warning about unsaved progress
- [add] Status dot on library cards and sidebar showing whether a game is currently running
- [add] Instance icon component with a fallback when the icon cannot load
- [fix] Keep the Install button busy until the new instance is open, and show a reason when it fails
- [fix] Discard the pack list when the player signs out so stale data does not appear on the next session
- [fix] Open another instance's overview only once the switch to it has succeeded
- [fix] Start an instance from its card only once its own pack state is known
- [fix] Fall back to the first instance by name when the currently open one is removed
- [fix] Leave the whole-tile click of a featured pack to the mouse so keyboard activation is not doubled
- [fix] Show the tab focus ring again when focus comes from the keyboard
- [fix] Close the stop dialog once its game is no longer running
- [fix] Say that another modpack is being played next to the blocked repair button
- [refactor] Reorganise the source tree into screens, pages, components, and hooks directories
- [refactor] Move reusable UI primitives into a components/ui directory
- [refactor] Extract shared tab components (underline and segment styles) into a single tabs module with centralised keyboard focus ring logic
- [refactor] Switch all imports from relative paths to the @ path alias

### core

- [add] Per-pack instances so each modpack gets its own isolated folder and state
- [add] Pack offers endpoint fetching the list of packs the app provides
- [add] Game stop command that kills the running process and reports the exit as player-initiated
- [add] Last-view persistence so the launcher reopens the library or the last instance on next launch
- [add] Minecraft version and loader kind exposed in the pack state for display on cards and tiles
- [add] Repair and game launch now block each other, preventing file changes while the game runs and vice versa
- [fix] Give a new channel its default instance also when a different pack is requested first
- [fix] Claim the game lock before checking for a repair, and the repair lock before checking for a game
- [fix] Count a stop only once the kill signal has been sent
- [fix] Leave the modpack out of the Discord presence while the library is open

### shell

- [add] Tauri commands for listing packs, finding an instance by pack, stopping the game, and getting/setting the last view
- [add] Library page variant in the Discord Rich Presence
- [chore] Bump @createrington/ui to 0.11.2
- [chore] Resolve the @ path alias in vitest so tests run with the new import style

### install

- [add] Typed install-waiting status distinguishing between waiting for another modpack in this launcher and waiting for another launcher entirely
- [fix] Call the shared-lock wait callback on every poll attempt so the waiting reason can update in real time
- [refactor] Annotate instance origin without using it to identify the pack

## v0.3.2 (2026-10-15)

### ui

- [add] Screenshots page in the sidebar showing a thumbnail grid of every screenshot taken in the game, with a full-size viewer that supports arrow-key navigation, copy to clipboard, reveal in file manager, and delete
- [add] Content search filter dialog with category checkboxes, sort order menu, and Modrinth-specific filters for environment, age, license, and open-source-only, with a live result count
- [fix] Grow every column on the downloads page with the window width instead of only the name column
- [fix] Grow the servers page columns with the window like the contents table, and overlap player heads instead of spacing them apart
- [fix] Show the result count only for the search it was counted for, not for a stale query
- [fix] Keep each category together with its subcategories in one column in the filter dialog
- [fix] Name a missing or withdrawn modpack in the download history instead of leaving it blank
- [fix] Name the sort order shown when no explicit sort is picked

### core

- [add] Screenshot listing, thumbnail generation, clipboard copy, and trash-based delete for the screenshots of an instance
- [add] Content categories endpoint fetching the category tree from the app for a given content kind and site
- [add] Content search accepts filters (categories, sort, environment, age, license, open source) and a result count query
- [add] Pack endpoints addressed by slug instead of a fixed path, with the slug encoded as a single path component
- [fix] Keep each changelog read this run in memory instead of asking the site again on every view
- [fix] Send Modrinth no more categories than the limit instead of silently sending them all
- [fix] Accept only one plain path component as a screenshot name, rejecting path traversal attempts
- [refactor] Extract shared column-width calculation into a reusable track-widths helper with tests
- [refactor] Extract date-label formatting into a shared when helper reused by downloads and screenshots

### shell

- [add] Tauri commands for listing screenshots, serving full images and thumbnails, copying to clipboard, deleting, revealing, and opening the screenshots folder
- [add] Custom protocol handlers for screenshot images and thumbnails so the window can display them through the content security policy
- [chore] Test the shared column-width helper and the category grouping logic

## v0.3.1 (2026-10-12)

### ui

- [add] Servers page in the sidebar listing every server of every installed modpack with its online status, player count, and message of the day rendered with Minecraft formatting
- [add] Search, filter by modpack, star favourite servers, and hide servers you do not want to see on the Servers page
- [add] Join button that launches the game directly into a server through quick play, skipping the title screen on versions that support it
- [add] Modpack choice dialog when joining a server that belongs to more than one installed modpack
- [add] Starred tab on the Servers page showing only your favourite servers across all modpacks
- [fix] Show a spinner and a shorter status line while the browser sign-in tab is open instead of a static message
- [fix] Show a server as offline when its status check fails instead of leaving it in a perpetual checking state
- [fix] Key player head samples by their position in the row so heads do not flicker when the list updates

### core

- [add] Server status pinging with DNS SRV resolution, reading the typed port and up to twelve real players from any response shape
- [add] Message of the day parser that reads the JSON chat format and its colour, bold, italic, strikethrough, and obfuscated spans
- [add] Server list reader with NBT parsing, a depth limit and a size limit for safety, loading the game folder's servers.dat
- [add] Stars and hidden-server state stored in SQLite, falling back to memory when the database cannot be opened
- [add] Server address canonicalization so stars and statuses are kept under a single key regardless of how the address was typed
- [add] Quick play multiplayer launch argument passed to game versions whose profile declares the feature
- [fix] Keep cached status data intact when a later check fails instead of clearing what was already shown
- [fix] Skip a modpack whose server list file cannot be read instead of failing the entire server load
- [fix] Treat a session-server error as transient instead of caching it as "no skin"

### shell

- [add] Tauri commands for listing servers, checking status, toggling stars, hiding, adding custom servers, and starting the game on a chosen server
- [add] Support data-scheme images in the content security policy so server icons encoded as Base64 can be displayed
- [fix] Pass the server address to the game start command as a resolved address string

### docs

- [fix] Name both images of the Discord Rich Presence on hover so Discord shows a tooltip instead of a blank pop-up

## v0.3.0 (2026-10-11)

### ui

- [add] Open the game folder of a modpack from its Options page so you can browse saves, screenshots, and configs directly

### core

- [add] Each channel keeps its files in a dedicated data folder identified by the application ID, so dev, staging, and production builds never share state
- [add] Instance folders are named after the modpack (preserving the original casing and Unicode characters) instead of using channel-prefixed slugs
- [add] Folder names use spaces as separators, number collisions with parentheses, and cap names at 64 characters or 200 bytes for filesystem safety
- [fix] Lock an instance folder once an install into it begins so a concurrent rename cannot move files out from under a running download
- [fix] Cap a folder name by its byte length too, not only by character count, preventing names that exceed filesystem limits on some platforms
- [refactor] Replace per-channel filename helpers with a single application identifier, making all internal file names channel-agnostic constants
- [refactor] Remove legacy game-folder adoption so old bare folders without instance metadata are left in place instead of being silently converted
- [refactor] Share the instance list across installers with an Arc-wrapped mutex so folder lookups are consistent

### shell

- [chore] Pass the channel-specific Tauri config overlay to the staging build so the correct application identifier is compiled in

### docs

- [chore] Document channels, application identifiers, and the data folder layout in the README

## v0.2.1 (2026-10-11)

### ui

- [add] Discord Rich Presence toggle in the settings that shows the current page while the launcher is open and the running game while it plays
- [add] Downloads page listing all past downloads with their status, failure reason, and a forget action
- [add] Manual download dialog for blocked CurseForge files that shows a browser link, checks whether the file already exists locally, and continues the install once it is found
- [add] Modpack project icon in the sidebar and instance header, with a fallback to the launcher's own art when the icon does not load
- [add] Delete modpack-owned content files (not just user-added ones) with a persistent removal flag so re-syncing the pack does not restore them
- [fix] Serialize content actions per instance so two clicks cannot race on the same modpack folder
- [fix] Show a project installed from the other site as installed in the add content dialog
- [fix] Spread table columns over the full width of the window instead of fixed widths
- [fix] Refresh the shown instance without taking the window down when the list fails to load
- [fix] Close the downloads panel when the title bar area is pressed
- [fix] Shorten the update button in the content detail to "Update"
- [fix] Round the modpack icon in the download rows

### core

- [add] Download history stored in SQLite with schema migration, recording completed, cancelled, and failed downloads
- [add] Host allowlist restricting downloads to known CDNs so files are never fetched from an unexpected origin
- [add] Look up a blocked CurseForge file on Modrinth and open the content folder for manual placement
- [add] Name and describe instances from the modpack's published project metadata (name, icon, summary, page link)
- [add] Discord Rich Presence via IPC, running from a single background task that recovers a missing or late Discord client
- [fix] Flip a content switch without locking the page
- [fix] Describe an instance from one caller at a time to prevent data races
- [fix] Name a modpack download after the instance as its on-disk record says
- [fix] Keep only what an instance shows of its project and read a stored project leniently
- [fix] Read a pack whose project this launcher cannot parse without failing the install

### shell

- [add] Tauri commands for the Discord presence toggle and download history queries
- [chore] Wire DISCORD_CLIENT_ID through the staging build environment

## v0.2.0 (2026-10-10)

### ui

- [add] Sidebar navigation with collapsible rows holding the modpack's Options, Contents, and Versions pages
- [add] Options page replacing the settings sheet, with per-modpack memory allocation
- [add] Downloads button and panel in the title bar showing active and completed download progress
- [add] Contents page listing every file in a modpack with source, status, and version columns, with virtualized scrolling for large lists
- [add] Add Content dialog for searching and installing mods, resource packs, and shaders from CurseForge or Modrinth
- [add] Content detail dialog showing project description, gallery images in a lightbox, and a versions tab with per-version changelogs
- [add] Content management controls per row: enable/disable switch, update, remove, and reinstall through a context menu
- [add] Content management toggle per modpack that shows or hides the management controls on the Contents page
- [add] CurseForge API key setting so the player can query CurseForge directly instead of through the app
- [add] Toast notifications when an install, update, repair, or removal finishes, held while the window is not in front
- [add] Required update screen that blocks the launcher when the app requires a newer build
- [add] Rich text renderer for content descriptions with Markdown-like formatting, tested with vitest
- [fix] Label the release notes buttons Previous and Next instead of arrows
- [fix] Size the release notes dialog to the window's height
- [fix] Keep the sidebar's button visible during the check-before-play step
- [fix] Start the downloads meter fresh for every run
- [fix] Give a table's loading rows the same height as its data rows
- [refactor] Drop the unread kept flag from the main action

### core

- [add] Content browsing from CurseForge and Modrinth behind a unified interface with search, detail, versions, and changelog
- [add] CurseForge direct queries with the player's own API key stored in the OS keyring, falling back to the app proxy when no key is set
- [add] CurseForge key lifecycle: set (validated before saving), clear, and status (none, set, refused)
- [add] Content operations: add, switch version, update, and remove content files with full record keeping
- [add] File origin tracking recording where every file in an instance came from (CurseForge, Modrinth, CDN, storage, manual)
- [add] Inspection cache that remembers what each file reports about itself (mod ID, version) across content listings
- [add] Instance model giving every modpack its own on-disk instance with isolated state
- [add] File format versioning for the launcher's own files (settings, state, journal) so a newer launcher can read older formats
- [add] Required update support: every API request sends the launcher version and platform, and the app can refuse outdated builds with HTTP 426
- [add] Content management switch per modpack controlling whether file-level management is available
- [fix] Identify files placed by hand using their hash and record them as manually added
- [fix] Keep one entry per project when recording matched files
- [fix] Sort the contents listing the same way on every platform
- [fix] Refuse a journal written by a newer launcher up front and log the refused file
- [fix] Keep settings the launcher does not know when a file is written back
- [fix] Keep a downgrade, confirm a slug match by mod ID, and place no file before every check passes

### shell

- [add] Tauri commands for content search, project detail, file listing, adding, removing, switching, updating, enabling, disabling, and configuring the CurseForge key
- [add] Build, publish, and self-update on Linux with AppImage and .deb packages (Ubuntu 22.04, glibc 2.35 floor)
- [fix] Switch Linux keyring from kernel keyring (lost on logout) to Secret Service so sign-in persists across sessions

### chore

- [chore] Build Linux packages natively on Ubuntu 22.04 with AppImage and .deb targets
- [chore] Add a vitest runner with tests for the rich text parser and fix the faults the tests found
- [chore] Add CI scripts for publishing and unpublishing Linux packages
- [chore] Add a CI test job that runs the frontend test suite

## v0.1.9 (2026-10-04)

### ui

- [add] Crash notice explains why the game crashed when its log says so (currently: out of memory) and offers a Share log button that uploads the log to mclo.gs with personal info masked
- [add] Share log button in the settings panel for uploading the game log outside of a crash
- [add] Repair button on the crash notice so the player can re-check game files without opening settings
- [fix] Hide the log folder link and the update offer while the launcher is still loading, unless the update is already installing or failed
- [fix] Put "Older" on the left and "Newer" on the right in the release notes navigation
- [refactor] Shorten progress labels ("Downloading Java" to "Downloading...") and install labels in the versions tab ("Install 1.3.3" to "Install")

### core

- [add] Detect an out-of-memory crash by reading the tail of the game log for known Java heap errors
- [add] Upload the game log to mclo.gs, masking the system user name, folder paths, access tokens, and JWT-shaped strings before anything leaves the machine
- [add] Refuse an install that does not fit on the drive by checking free disk space before downloading (Windows only, skipped elsewhere)
- [add] Report how much space the install needs and how much is free when the drive runs full during an install
- [add] Retry downloads with exponential backoff, respect the server's Retry-After header, and stop retrying permanent refusals (404, 403)
- [add] Keep downloading the rest of a batch when individual files are refused or do not match, collecting up to eight failures before stopping
- [fix] Write the pack's manifest.json into the game folder so the modpack's in-game menus can read the installed version
- [fix] Restore a missing manifest from the pack zip before starting the game, only when it belongs to the installed release
- [fix] Warn when a pack's manifest names a different version than the one the app announced

### shell

- [add] Tauri command for sharing the game log and pass the crash cause to the UI alongside the exit code

### chore

- [chore] Add a CI job that cross-compiles and lints the Rust code for Windows (x86_64-pc-windows-msvc) with cargo-xwin

## v0.1.8 (2026-10-04)

### ui

- [add] Versions tab on the modpack page with a paginated table of installable releases showing release date, Minecraft version, and mod loader
- [add] Changelog dialog for each release displaying which mods were added, updated, or removed, with icons, file-version labels, and links to CurseForge
- [add] Markdown renderer for publisher notes inside the changelog dialog
- [add] Release notes dialog in the player menu showing what changed in the launcher, with a badge when notes are unseen after an update
- [add] Cancel button on the action bar during install or update, available until the installed release starts being replaced
- [add] Remove option in the settings panel that deletes the modpack's game folder with all its worlds, settings, and screenshots
- [add] Update button on the action bar when an older release is kept, switching to the newest one
- [add] Custom tooltips replacing native title hints, appearing on hover and on keyboard focus after Tab
- [add] Version badges ("installed", "latest") next to the release version on the modpack page and in the changelog dialog
- [add] Launcher wordmark on the sign-in and loading screens
- [refactor] Combine the two last loading-screen steps into a single progress line

### core

- [add] Paginated releases API for fetching installable modpack releases with their per-mod changelogs
- [add] Install a named older release of the modpack and keep it from being overwritten by automatic updates
- [add] Remove an installed modpack by deleting its instance folder while keeping the shared runtime (Java, Minecraft, loader)
- [add] Cancel a running install or repair, stopping after the current file and preserving downloaded files for the next run
- [add] Release-notes reader that bundles per-channel notes into the binary, tracks which version the player last saw, and flags unseen updates
- [add] Web-link validator that allows only HTTPS addresses with visible ASCII characters to be opened in the browser
- [fix] Drop the kept mark once a kept release becomes the newest again so it follows updates normally
- [fix] Mark release notes as seen only once they appear on screen, not when the dialog component mounts

### shell

- [add] Tauri commands for fetching paginated releases, installing a named release, installing the newest, cancelling, removing, reading release notes, marking them seen, and opening validated web links
- [add] Allow mod icon images from media.forgecdn.net in the content security policy

## v0.1.7 (2026-10-04)

### ui

- [add] Launcher frame with a custom title bar, minimize/maximize/close buttons, and back/forward navigation arrows
- [add] Sidebar showing the modpack with install/update/play status, a settings button, launcher update notification, and a player menu with sign-out
- [add] Modpack page with a background image, version info, and an action bar that shows download progress during install or update
- [add] Sign-in screen with a backdrop image and a loading bar that tracks each step of the sign-in process
- [add] Settings panel with memory slider, repair button, and log folder access
- [add] Error boundary that catches rendering failures and shows a recovery screen with the title bar intact
- [refactor] Split the single-file App component into dedicated screens, hooks, and library modules

### core

- [add] Sign-in step tracking that reports which service (Microsoft, Xbox Live, XSTS, Minecraft, profile, membership) is being contacted
- [add] Pack state query that checks whether the modpack needs to be installed, updated, or is ready to play without downloading anything
- [refactor] Split Xbox authentication into separate user-token and XSTS-token requests for step-by-step progress reporting

### shell

- [add] Tauri commands for reading the current sign-in step and querying the pack state
- [add] Window capabilities for title-bar dragging, minimize, maximize toggle, and close
- [fix] Set the smallest window size to 916x605 to fit the new layout and enable frameless mode with shadow

## v0.1.6 (2026-10-03)

### core

- [add] Full modpack installation pipeline that downloads and assembles Java, Minecraft, NeoForge, and the modpack without manual steps
- [add] Launch Minecraft from the launcher with session validation, process tracking, and crash detection
- [add] Memory allocation setting with system-aware min/max/step limits, persisted per instance
- [add] Pack update that re-downloads changed files and repair that re-verifies every file from scratch
- [add] Instance lock so a second launcher waits for the first to finish installing instead of conflicting
- [add] API client methods for fetching pack metadata and release data from the app
- [fix] Clean up on-disk state when a release is withdrawn so the pack stays playable
- [fix] Keep two releases from mixing files when the app publishes while an install is running
- [fix] Reject stale NeoForge processor outputs and refuse an unreadable loader name instead of producing a broken install
- [fix] Rejoin an install that is already running and validate a Java runtime before writing to disk
- [fix] Clean up partial downloads on cancellation and strip server addresses from debug output

### ui

- [add] Play button that installs the modpack on first click and launches Minecraft, with step-by-step progress and download size
- [add] Memory slider that lets the player choose how much RAM the game gets, shown in GB
- [add] Repair link in the launcher footer that re-checks every game file
- [add] Crash indicator with a link to the log folder when the game exits abnormally
- [add] "Waiting for another launcher to finish" message when a second instance is installing
- [fix] Return to the sign-in screen with the correct error when a membership, ban, or session expiry is detected during play

### shell

- [add] Tauri commands for install, repair, install status, game start, game status, memory get, and memory set
- [add] Launcher window minimizes when the game starts and restores when it exits
- [fix] Distinguish a failed token renewal from a fully expired sign-in so the UI can show the right recovery action

### chore

- [add] Send structured release notes (type, title, description per change) to the app alongside the plain-text version
- [add] Fail the announce step when the assembled release notes exceed the app's character limit
- [fix] Let the Java install tests pass on ARM machines where Mojang ships no Java runtime

## v0.1.5 (2026-10-01)

### core

- [add] Authenticate with the Createrington app after signing in with Microsoft, so only members can use the launcher
- [add] API client crate for the launcher endpoints of the main app (challenge, verify, refresh, logout)
- [add] Membership gate that admits known players offline when the app is unreachable, but blocks non-members and banned players immediately
- [add] Bind each app refresh token to the player it belongs to, preventing one player from using another's session
- [add] Detect multiplayer-disabled and multiplayer-banned accounts from Mojang's session join response
- [add] Single-instance lock per channel so only one launcher runs at a time, with the second one bringing the first to the foreground
- [add] Write a rotating log file per channel to the app log directory for diagnosing failures

### ui

- [add] "Apply to join" button shown when the player is not a Createrington member
- [add] "Try again" button when the app is unreachable, both on the sign-in screen and while signed in
- [add] "Open log folder" link in the launcher footer
- [fix] Pass the full auth failure object to the UI so error-specific actions (apply, retry) can be shown

### shell

- [add] Content security policy restricting scripts, styles, fonts, images, and connections to known origins
- [add] Tauri commands for opening the membership application page and the log folder
- [add] Log plugin with UTC timestamps, 1 MB rotation, and stdout mirroring
- [add] Log panics so crashes appear in the log file
- [refactor] Extract the update-check logic into a separate function and log failures instead of silently swallowing them
- [fix] Strip the sign-in URL from browser-open error messages to avoid leaking it into logs

### chore

- [chore] Add a plain `cargo check` step to CI to catch missing non-dev dependencies
- [chore] Update the installer sidebar image with the missing team member

## v0.1.4 (2026-09-30)

- [add] Createrington logo as the app icon, replacing the default Tauri placeholder
- [add] Custom sidebar and header artwork for the Windows NSIS installer
- [remove] Unused icon formats not needed for Windows-only builds (macOS .icns, UWP Square*.png, StoreLogo.png)
- [chore] Document the icon and installer art generation pipeline in the README

## v0.1.3 (2026-09-30)

### ui

- [add] Sign-in screen with a Microsoft button, signed-in state showing the player head and a sign-out link
- [add] Update banner that appears when a newer version is available and lets the user install it in place
- [fix] Crop the player head correctly from legacy 64x32 skins

### core

- [add] Microsoft sign-in with PKCE, Xbox Live, XSTS and Minecraft token exchange
- [add] Persist the Microsoft refresh token in the OS credential store, scoped per build channel
- [add] Session restore on launch and cancellable browser sign-in
- [add] Update check against the app API, gated by channel and a compiled-in signing key

### shell

- [add] Tauri commands for sign-in, sign-out, restore, cancel, update check and update install
- [add] Updater plugin wired for passive installs with per-channel signature verification
- [fix] Give the update download its own timeout so a large installer does not hit the five-second check limit

### chore

- [add] Developer scripts for returning to dev after a merge and syncing after a release
- [add] CI helpers for fetching individual secrets, signing installers, verifying signatures and announcing releases to the app
- [fix] Let branch scripts finish when dev has unpushed commits instead of failing the fast-forward
- [fix] Check the signing key before building and mask fetched secrets in CI logs
- [fix] Report malformed release notes as an announcement failure instead of silently passing

## v0.1.2 (2026-09-29)

- [fix] Clear cached build artifacts before building so the installer collected is always the one just built
- [fix] Match the installer filename by version to avoid picking up a stale installer from a previous build
- [chore] Remove the test trigger from the staging build workflow

## v0.1.1 (2026-09-29)

- [add] Staging build workflow that cross-compiles the Windows installer and publishes it to the package registry
- [add] Bundle channel-specific release notes into the binary at build time based on LAUNCHER_CHANNEL
- [add] Show the build channel (dev, staging, production) in the launcher version footer
- [chore] Add a CI pipeline that checks formatting, linting, types, and Rust correctness on every pull request
- [chore] Add Prettier, ESLint, and a Husky pre-commit hook for consistent code formatting
- [chore] Add a version consistency check script used by the staging build
