// What the release scripts share about the app they talk to.

// Every platform a release is built for. A platform missing here is one whose
// offered version the prune does not know about.
export const PLATFORMS = ["windows-x86_64", "linux-x86_64"];

// The address of `path` at the app in LAUNCHER_PUBLISH_URL, or undefined when
// that is not set.
export function appUrl(path) {
  const base = process.env.LAUNCHER_PUBLISH_URL;
  return base ? `${base.replace(/\/+$/, "")}${path}` : undefined;
}
