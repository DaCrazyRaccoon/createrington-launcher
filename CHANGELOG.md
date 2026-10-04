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
