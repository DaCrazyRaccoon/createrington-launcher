// Fails on a comment in UI code: the readme allows none there, so what a
// comment would say goes into a name. Directives to a tool are not comments in
// that sense and stay: eslint-disable and friends, @ts-expect-error and
// friends, prettier-ignore, @vite-ignore, a __PURE__ annotation, a
// triple-slash reference, and a licence header.

const DIRECTIVES = [
  /^\s*eslint(?:-disable|-enable|-disable-line|-disable-next-line)?(?:\s|$)/,
  /^\s*global(?:s)?\s/,
  /^\s*@ts-(?:expect-error|ignore|nocheck|check)\b/,
  /^\s*prettier-ignore\b/,
  /^\s*@vite-ignore\s*$/,
  /^\s*[#@]__PURE__\s*$/,
  /^\/\s*<reference\s/,
  /SPDX-License-Identifier:|@license\b/,
];

export default {
  meta: {
    type: "suggestion",
    docs: {
      description:
        "no comments in UI code: fold what matters into the names and delete the rest",
    },
    schema: [],
    messages: {
      comment:
        "No comments in UI code (readme, Contributing): fold what matters into the names and delete the rest.",
    },
  },

  create(context) {
    return {
      Program() {
        for (const comment of context.sourceCode.getAllComments()) {
          if (comment.type === "Shebang") continue;
          if (DIRECTIVES.some((directive) => directive.test(comment.value))) {
            continue;
          }
          context.report({ loc: comment.loc, messageId: "comment" });
        }
      },
    };
  },
};
