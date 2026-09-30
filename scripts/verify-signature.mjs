import { createHash, createPublicKey, verify } from "node:crypto";
import { readFileSync } from "node:fs";

const ED25519_SPKI_PREFIX = Buffer.from("302a300506032b6570032100", "hex");

function fail(message) {
  console.error(`Signature check failed: ${message}`);
  process.exit(1);
}

function decodeLines(encoded, what) {
  const text = Buffer.from(encoded.trim(), "base64").toString("utf8");
  const lines = text.split("\n").map((line) => line.trimEnd());
  if (!lines[0]?.startsWith("untrusted comment:")) {
    fail(`${what} is not in the format the Tauri signer writes`);
  }
  return lines;
}

const [file, version] = process.argv.slice(2);
const encodedKey = process.env.LAUNCHER_UPDATER_PUBLIC_KEY;

if (!file || !version) {
  fail("usage: node scripts/verify-signature.mjs <file> <version>");
}
if (!encodedKey) fail("LAUNCHER_UPDATER_PUBLIC_KEY is not set");

const keyBytes = Buffer.from(
  decodeLines(encodedKey, "the public key")[1],
  "base64",
);
if (keyBytes.length !== 42 || keyBytes.subarray(0, 2).toString() !== "Ed") {
  fail("the public key is not an Ed25519 minisign key");
}
const keyId = keyBytes.subarray(2, 10);
const publicKey = createPublicKey({
  key: Buffer.concat([ED25519_SPKI_PREFIX, keyBytes.subarray(10)]),
  format: "der",
  type: "spki",
});

const signatureLines = decodeLines(
  readFileSync(`${file}.sig`, "utf8"),
  "the signature",
);
const signatureBytes = Buffer.from(signatureLines[1], "base64");
const trustedComment = signatureLines[2]?.replace(/^trusted comment: /, "");
const globalSignature = Buffer.from(signatureLines[3] ?? "", "base64");

if (signatureBytes.length !== 74 || trustedComment === undefined) {
  fail("the signature is incomplete");
}
if (signatureBytes.subarray(0, 2).toString() !== "ED") {
  fail("the signature is not a prehashed Ed25519 minisign signature");
}
if (!signatureBytes.subarray(2, 10).equals(keyId)) {
  fail(
    "the installer was signed with a different key than LAUNCHER_UPDATER_PUBLIC_KEY",
  );
}

const signature = signatureBytes.subarray(10);
const digest = createHash("blake2b512").update(readFileSync(file)).digest();

if (!verify(null, digest, publicKey, signature)) {
  fail("the signature does not match the installer");
}
if (
  !verify(
    null,
    Buffer.concat([signature, Buffer.from(trustedComment, "utf8")]),
    publicKey,
    globalSignature,
  )
) {
  fail("the signed comment was changed after signing");
}

const signedVersion = trustedComment
  .split("\t")
  .find((field) => field.startsWith("version:"))
  ?.slice("version:".length);
if (signedVersion !== version) {
  fail(
    `the signature is bound to version ${JSON.stringify(signedVersion)}, expected ${JSON.stringify(version)}`,
  );
}

console.log(
  `Signature matches the installer, the public key and version ${version}`,
);
