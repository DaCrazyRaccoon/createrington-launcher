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
