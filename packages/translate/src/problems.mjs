import { parse } from "@messageformat/parser";

// Plain JavaScript on purpose: scripts/locales.mjs runs the same check in
// node, with no build step, on the files a translator sends.

/**
 * @typedef {{ kind: "braces", reason: string }
 *   | { kind: "values", wanted: string[], given: string[] }
 *   | { kind: "elements" }
 *   | { kind: "addresses", added: string[] }} Fault
 */

function namesOf(tokens) {
  return tokens.flatMap((token) => {
    if (token.type === "content" || token.type === "octothorpe") return [];
    const within = (token.cases ?? []).flatMap((form) => namesOf(form.tokens));
    return [token.arg, ...within];
  });
}

function tagsOf(text) {
  return [...text.matchAll(/<\/?([0-9]+)\/?>/g)].map((found) => found[0]);
}

const sorted = (values) => [...new Set(values)].sort();

const signed = (marks) => [...marks].sort().join();

// A message with forms comes out as one of them: a mark every form carries
// is in the message once per form and on the screen once.
function marksOf(tokens) {
  let ways = [[]];
  for (const token of tokens) {
    const here =
      token.type === "content"
        ? [tagsOf(token.value)]
        : (token.cases ?? []).flatMap((form) => marksOf(form.tokens));
    if (here.length === 0) continue;
    const joined = ways.flatMap((before) =>
      here.map((marks) => [...before, ...marks]),
    );
    ways = [...new Map(joined.map((way) => [signed(way), way])).values()];
  }
  return ways;
}

function linksOf(text) {
  return [...text.matchAll(/(https?:\/\/|www\.)[^\s"<>]+/gi)].map(
    (found) => found[0],
  );
}

/**
 * What is wrong with a translation of an English message: it may reword and
 * reorder, but it carries the same values and elements and adds no address.
 *
 * @param {string} message
 * @param {string} translation
 * @returns {Fault[]}
 */
export function faultsOf(message, translation) {
  let translated;
  try {
    translated = parse(translation);
  } catch (error) {
    return [{ kind: "braces", reason: String(error.message).split("\n")[0] }];
  }
  const faults = [];
  const english = parse(message);
  const wanted = sorted(namesOf(english));
  const given = sorted(namesOf(translated));
  if (wanted.join() !== given.join()) {
    faults.push({ kind: "values", wanted, given });
  }
  const marked = marksOf(english).map(signed);
  if (marksOf(translated).some((marks) => !marked.includes(signed(marks)))) {
    faults.push({ kind: "elements" });
  }
  const known = new Set(linksOf(message));
  const added = linksOf(translation).filter((link) => !known.has(link));
  if (added.length > 0) faults.push({ kind: "addresses", added });
  return faults;
}
