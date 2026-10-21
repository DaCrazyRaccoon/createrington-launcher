// Publishes release files to the maven bucket on R2, the launcher's public
// download host, and takes them down again. Signs the S3 requests itself so
// the runner needs nothing but Node.
//
// usage: node scripts/maven.mjs publish <prefix> <version> <file>...
//        node scripts/maven.mjs unpublish <prefix> <version> <file>...
//        node scripts/maven.mjs unpublished <prefix> <version> <file>...
//        node scripts/maven.mjs prune <prefix> <keep> [version]...
//        node scripts/maven.mjs versions <prefix> <file>
//
// Every file is read from release/ together with its .sha256 and .sig and
// stored as <prefix>/<version>/<name>. `unpublished` fails when one of the
// files is already there. `prune` deletes every version under the prefix but
// the newest <keep> and the versions named after it (the ones testers are
// offered), so what is being served always stays. `versions` writes the
// versions under the prefix to a file, one per line, for the app to learn
// which ones remain. R2_ACCOUNT_ID, R2_ACCESS_KEY_ID, R2_SECRET_ACCESS_KEY
// and R2_BUCKET come from the environment.
import { createHash, createHmac } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";

const REGION = "auto";
const SERVICE = "s3";
const TIMEOUT_MS = 10 * 60 * 1000;
const USAGE = [
  "usage: node scripts/maven.mjs <publish | unpublish | unpublished> <prefix> <version> <file>...",
  "       node scripts/maven.mjs prune <prefix> <keep> [version]...",
  "       node scripts/maven.mjs versions <prefix> <file>",
].join("\n");

function fail(message) {
  console.error(`::error::${message}`);
  process.exit(1);
}

function settings() {
  const values = {};
  for (const name of [
    "R2_ACCOUNT_ID",
    "R2_ACCESS_KEY_ID",
    "R2_SECRET_ACCESS_KEY",
    "R2_BUCKET",
  ]) {
    const value = process.env[name];
    if (!value) fail(`${name} is not set`);
    values[name] = value;
  }
  return {
    host: `${values.R2_ACCOUNT_ID}.r2.cloudflarestorage.com`,
    bucket: values.R2_BUCKET,
    accessKeyId: values.R2_ACCESS_KEY_ID,
    secretAccessKey: values.R2_SECRET_ACCESS_KEY,
  };
}

const sha256 = (data) => createHash("sha256").update(data).digest("hex");
const hmac = (key, data) => createHmac("sha256", key).update(data).digest();

const encode = (text) =>
  encodeURIComponent(text).replace(
    /[!'()*]/g,
    (c) => `%${c.charCodeAt(0).toString(16).toUpperCase()}`,
  );

const encodePath = (path) => path.split("/").map(encode).join("/");

const encodeQuery = (query) =>
  Object.keys(query)
    .sort()
    .map((name) => `${encode(name)}=${encode(query[name])}`)
    .join("&");

function signed(config, method, key, body, query = {}) {
  const now = new Date();
  const amzDate = now.toISOString().replace(/[-:]/g, "").replace(/\.\d+/, "");
  const date = amzDate.slice(0, 8);
  const scope = `${date}/${REGION}/${SERVICE}/aws4_request`;
  const path = encodePath(`/${config.bucket}/${key}`);
  const canonicalQuery = encodeQuery(query);
  const payloadHash = sha256(body ?? "");
  const headers = {
    host: config.host,
    "x-amz-content-sha256": payloadHash,
    "x-amz-date": amzDate,
  };
  const signedHeaders = Object.keys(headers).sort().join(";");
  const canonicalHeaders = Object.keys(headers)
    .sort()
    .map((name) => `${name}:${headers[name]}\n`)
    .join("");
  const canonicalRequest = [
    method,
    path,
    canonicalQuery,
    canonicalHeaders,
    signedHeaders,
    payloadHash,
  ].join("\n");
  const stringToSign = [
    "AWS4-HMAC-SHA256",
    amzDate,
    scope,
    sha256(canonicalRequest),
  ].join("\n");
  const dateKey = hmac(`AWS4${config.secretAccessKey}`, date);
  const regionKey = hmac(dateKey, REGION);
  const serviceKey = hmac(regionKey, SERVICE);
  const signingKey = hmac(serviceKey, "aws4_request");
  const signature = createHmac("sha256", signingKey)
    .update(stringToSign)
    .digest("hex");

  return {
    url: `https://${config.host}${path}${canonicalQuery ? `?${canonicalQuery}` : ""}`,
    headers: {
      ...headers,
      authorization: `AWS4-HMAC-SHA256 Credential=${config.accessKeyId}/${scope}, SignedHeaders=${signedHeaders}, Signature=${signature}`,
    },
  };
}

async function request(config, method, key, body, query) {
  const { url, headers } = signed(config, method, key, body, query);
  try {
    return await fetch(url, {
      method,
      headers,
      body,
      signal: AbortSignal.timeout(TIMEOUT_MS),
    });
  } catch (error) {
    fail(
      `${method} ${url} did not answer (${error.cause?.code ?? error.name})`,
    );
  }
}

async function explain(response) {
  const text = (await response.text()).trim();
  return `HTTP ${response.status}${text ? `: ${text.slice(0, 500)}` : ""}`;
}

const names = (files) =>
  files.flatMap((file) => [file, `${file}.sha256`, `${file}.sig`]);

async function publish(config, prefix, version, files) {
  for (const name of names(files)) {
    const key = `${prefix}/${version}/${name}`;
    const body = readFileSync(`release/${name}`);
    const response = await request(config, "PUT", key, body);
    if (!response.ok) {
      fail(`Uploading ${key} failed with ${await explain(response)}`);
    }
    console.log(`Published ${key}`);
  }
}

async function unpublish(config, prefix, version, files) {
  for (const name of names(files)) {
    const key = `${prefix}/${version}/${name}`;
    const response = await request(config, "DELETE", key);
    if (response.status === 404) {
      console.log(`${name} was not published`);
    } else if (response.ok) {
      console.log(`Deleted ${key}`);
    } else {
      fail(`Deleting ${key} failed with ${await explain(response)}`);
    }
  }
}

async function unpublished(config, prefix, version, files) {
  for (const file of files) {
    const key = `${prefix}/${version}/${file}`;
    const response = await request(config, "HEAD", key);
    if (response.status === 404) {
      console.log(`${file} is not published yet`);
    } else if (response.ok) {
      fail(`${file} is already published. Staging releases need a new version`);
    } else {
      fail(`Checking ${key} failed with ${await explain(response)}`);
    }
  }
}

async function keysUnder(config, prefix) {
  const keys = [];
  let token;
  do {
    const query = { "list-type": "2", prefix: `${prefix}/` };
    if (token) query["continuation-token"] = token;
    const response = await request(config, "GET", "", undefined, query);
    if (!response.ok) {
      fail(`Listing ${prefix} failed with ${await explain(response)}`);
    }
    const page = await response.text();
    for (const [, key] of page.matchAll(/<Key>([^<]*)<\/Key>/g)) keys.push(key);
    token = /<IsTruncated>true<\/IsTruncated>/.test(page)
      ? page.match(
          /<NextContinuationToken>([^<]*)<\/NextContinuationToken>/,
        )?.[1]
      : undefined;
  } while (token);
  return keys;
}

function compareVersions(a, b) {
  const parts = (version) =>
    version.split(".").map((part) => parseInt(part, 10) || 0);
  const [x, y] = [parts(a), parts(b)];
  for (let i = 0; i < Math.max(x.length, y.length); i += 1) {
    const difference = (x[i] ?? 0) - (y[i] ?? 0);
    if (difference !== 0) return difference;
  }
  return a.localeCompare(b);
}

async function keysByVersion(config, prefix) {
  const byVersion = new Map();
  for (const key of await keysUnder(config, prefix)) {
    const version = key.slice(prefix.length + 1).split("/")[0];
    if (!byVersion.has(version)) byVersion.set(version, []);
    byVersion.get(version).push(key);
  }
  return byVersion;
}

const newestFirst = (byVersion) =>
  [...byVersion.keys()].sort(compareVersions).reverse();

async function prune(config, prefix, keep, always) {
  const count = parseInt(keep, 10);
  if (!(count > 0)) fail(`prune keeps at least one version, not ${keep}`);
  const byVersion = await keysByVersion(config, prefix);
  const versions = newestFirst(byVersion);
  const kept = new Set([...versions.slice(0, count), ...always]);
  console.log(
    `${prefix} holds ${versions.length} versions, keeping ${[...kept].join(", ") || "none"}`,
  );
  for (const version of versions.filter((version) => !kept.has(version))) {
    for (const key of byVersion.get(version)) {
      const response = await request(config, "DELETE", key);
      if (!response.ok && response.status !== 404) {
        fail(`Deleting ${key} failed with ${await explain(response)}`);
      }
    }
    console.log(`Deleted ${version}`);
  }
}

async function versions(config, prefix, file) {
  const found = newestFirst(await keysByVersion(config, prefix));
  writeFileSync(file, found.map((version) => `${version}\n`).join(""));
  console.log(
    `${prefix} holds ${found.length} versions: ${found.join(", ") || "none"}`,
  );
}

const COMMANDS = { publish, unpublish, unpublished, prune, versions };

const [command, prefix, ...rest] = process.argv.slice(2);
if (!COMMANDS[command] || !prefix) fail(USAGE);
if (command === "prune") {
  const [keep, ...always] = rest;
  if (!keep) fail(USAGE);
  await prune(settings(), prefix, keep, always);
} else if (command === "versions") {
  if (rest.length !== 1) fail(USAGE);
  await versions(settings(), prefix, rest[0]);
} else {
  const [version, ...files] = rest;
  if (!version || files.length === 0) fail(USAGE);
  await COMMANDS[command](settings(), prefix, version, files);
}
