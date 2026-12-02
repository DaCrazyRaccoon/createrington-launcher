import { relative, sep } from "node:path";

const KEBAB = /^[a-z0-9]+(-[a-z0-9]+)*$/;

const kebabOf = (name) =>
  name
    .replace(/([a-z0-9])([A-Z])/g, "$1-$2")
    .replace(/([A-Z]+)([A-Z][a-z])/g, "$1-$2")
    .replace(/[_\s]+/g, "-")
    .toLowerCase();

export default {
  meta: {
    type: "suggestion",
    schema: [],
    messages: {
      name: "A file and its folders are named in kebab-case: {{name}} is {{kebab}}.",
    },
  },
  create(context) {
    return {
      Program(node) {
        const parts = relative(context.cwd, context.filename).split(sep);
        const file = parts.pop() ?? "";
        const names = [...parts, file.slice(0, file.indexOf("."))];
        for (const name of names) {
          if (KEBAB.test(name)) continue;
          context.report({
            node,
            loc: { line: 1, column: 0 },
            messageId: "name",
            data: { name, kebab: kebabOf(name) },
          });
        }
      },
    };
  },
};
