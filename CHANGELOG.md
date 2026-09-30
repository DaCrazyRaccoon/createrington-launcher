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
