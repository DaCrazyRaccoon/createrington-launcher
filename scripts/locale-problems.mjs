import { faultsOf } from "../packages/translate/src/problems.mjs";

// What is wrong with a translation of an English message, as texts for the
// person who wrote it. The check itself is the translate window's, which runs
// it as a translator types.

const listed = (names) => names.join(", ") || "none";

function worded(fault) {
  switch (fault.kind) {
    case "braces":
      return `the braces do not form a message: ${fault.reason}`;
    case "values":
      return `the values differ: ${listed(fault.given)} for ${listed(fault.wanted)}`;
    case "elements":
      return "the elements (<0>, </0>) differ from the English";
    default:
      return `an address the English does not have: ${fault.added.join(", ")}`;
  }
}

export function problemsOf(message, translation) {
  return faultsOf(message, translation).map(worded);
}
