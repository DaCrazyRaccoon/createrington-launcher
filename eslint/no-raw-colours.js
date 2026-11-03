// Fails on a colour written by hand in UI code: a Tailwind palette colour
// (red-600), white or black (bg-white/8), a hex or functional colour
// (#f16436, rgb(...)), and a hover, focus, active, pressed, selected or open
// fill that is not the shared `bg-hover` / `bg-selected` token. A colour has
// to come from a theme token so both themes get it. The real exceptions live
// in one allow list in eslint.config.js; what is left over from before the
// rule sits in eslint-suppressions.json, a baseline that only shrinks.

const PALETTE =
  "red|orange|amber|yellow|lime|green|emerald|teal|cyan|sky|blue|indigo|violet|purple|fuchsia|pink|rose|slate|gray|zinc|neutral|stone";

const STATE_FILL =
  "(?:(?:group|peer)-)?(?:hover|active|focus(?:-visible|-within)?|aria-(?:pressed|selected|expanded|current|checked)|data-\\[state=(?:active|open|on|checked)\\])";

const SHARED_FILL = "(?:hover|selected|transparent)";

// Tailwind's opacity suffix (/50, /[0.06]) and the important suffix (!).
const SUFFIX = "(?:/(?:\\d{1,3}|\\[[^\\]]+\\]))?!?$";

const CHECKS = [
  {
    name: "palette colour",
    pattern: new RegExp(`-(?:${PALETTE})-\\d{2,3}${SUFFIX}`),
  },
  {
    name: "white or black",
    pattern: new RegExp(`-(?:white|black)${SUFFIX}`),
  },
  {
    name: "hex colour",
    pattern:
      /(?<![&\w])#(?:[0-9a-f]{6}|[0-9a-f]{8}|(?=[0-9a-f]*[a-f])[0-9a-f]{3,4})(?!\w)/i,
  },
  {
    name: "functional colour",
    pattern: /\b(?:rgba?|hsla?|oklch|oklab|lab|lch|hwb)\(/,
  },
  {
    name: "state fill",
    pattern: new RegExp(`(?:^|:)${STATE_FILL}:bg-(?!${SHARED_FILL}$)`),
  },
];

function allowListFor(file, allowList) {
  return allowList
    .filter(({ in: only }) => only === undefined || file.endsWith(only))
    .map(({ match }) => new RegExp(match, "i"));
}

export default {
  meta: {
    type: "problem",
    docs: {
      description:
        "a colour in UI code comes from a theme token, never from a raw value",
    },
    schema: [
      {
        type: "object",
        properties: {
          allow: {
            type: "array",
            items: {
              type: "object",
              properties: {
                match: { type: "string" },
                in: { type: "string" },
                why: { type: "string" },
              },
              required: ["match", "why"],
              additionalProperties: false,
            },
          },
        },
        additionalProperties: false,
      },
    ],
    messages: {
      raw: "{{kind}} `{{token}}`: use a theme token, or add it to the allow list in eslint.config.js with the reason",
    },
  },

  create(context) {
    const file = context.filename.replaceAll("\\", "/");
    const allowed = allowListFor(file, context.options[0]?.allow ?? []);

    function check(node, text) {
      for (const token of text.split(/\s+/)) {
        if (token === "" || allowed.some((entry) => entry.test(token))) {
          continue;
        }
        const hit = CHECKS.find(({ pattern }) => pattern.test(token));
        if (hit) {
          context.report({
            node,
            messageId: "raw",
            data: { kind: hit.name, token },
          });
        }
      }
    }

    return {
      Literal(node) {
        if (typeof node.value === "string") check(node, node.value);
      },
      TemplateElement(node) {
        check(node, node.value.cooked ?? node.value.raw);
      },
    };
  },
};
