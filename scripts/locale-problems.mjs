import { parse } from "@messageformat/parser";

// What is wrong with a translation of an English message, as texts for the
// person who wrote it. A translation may reword and reorder, but it carries
// the same values and elements as the English and adds no address.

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

function linksOf(text) {
  return [...text.matchAll(/(https?:\/\/|www\.)[^\s"<>]+/gi)].map(
    (found) => found[0],
  );
}

const listed = (values) => [...new Set(values)].sort().join(", ");

export function problemsOf(message, translation) {
  let translated;
  try {
    translated = parse(translation);
  } catch (error) {
    const reason = String(error.message).split("\n")[0];
    return [`the braces do not form a message: ${reason}`];
  }
  const problems = [];
  const wanted = listed(namesOf(parse(message)));
  const given = listed(namesOf(translated));
  if (wanted !== given) {
    problems.push(
      `the values differ: ${given || "none"} for ${wanted || "none"}`,
    );
  }
  if (tagsOf(message).sort().join() !== tagsOf(translation).sort().join()) {
    problems.push("the elements (<0>, </0>) differ from the English");
  }
  const known = new Set(linksOf(message));
  const added = linksOf(translation).filter((link) => !known.has(link));
  if (added.length > 0) {
    problems.push(`an address the English does not have: ${added.join(", ")}`);
  }
  return problems;
}
