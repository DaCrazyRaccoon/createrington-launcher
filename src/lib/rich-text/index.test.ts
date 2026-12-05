import { describe, expect, test } from "vitest";
import type { ContentSite } from "../contents";
import {
  formatOf,
  linkUrl,
  parseRichText,
  pictureUrl,
  type RichBlock,
  type RichFormat,
  type RichInline,
} from ".";
import { isWebLink } from "../web-link";

const text = (value: string): RichInline => ({ kind: "text", text: value });
const code = (value: string): RichInline => ({ kind: "code", text: value });
const strong = (...children: RichInline[]): RichInline => ({
  kind: "strong",
  children,
});
const emphasis = (...children: RichInline[]): RichInline => ({
  kind: "emphasis",
  children,
});
const link = (url: string, ...children: RichInline[]): RichInline => ({
  kind: "link",
  url,
  children,
});
const image = (url: string, alt = ""): RichInline => ({
  kind: "image",
  url,
  alt,
});
const br: RichInline = { kind: "break" };

const paragraph = (...children: RichInline[]): RichBlock => ({
  kind: "paragraph",
  children,
});
const heading = (level: number, ...children: RichInline[]): RichBlock => ({
  kind: "heading",
  level,
  children,
});
const bullets = (...items: RichInline[][]): RichBlock => ({
  kind: "list",
  ordered: false,
  items,
});
const numbers = (...items: RichInline[][]): RichBlock => ({
  kind: "list",
  ordered: true,
  items,
});
const codeBlock = (value: string): RichBlock => ({ kind: "code", text: value });
const quote = (...children: RichBlock[]): RichBlock => ({
  kind: "quote",
  children,
});
const table = (...rows: RichInline[][][]): RichBlock => ({
  kind: "table",
  rows,
});
const rule: RichBlock = { kind: "rule" };

function joined(nodes: RichInline[]): RichInline[] {
  const result: RichInline[] = [];
  for (const node of nodes) {
    const last = result[result.length - 1];
    if (node.kind === "text" && last?.kind === "text") {
      result[result.length - 1] = text(last.text + node.text);
    } else if ("children" in node) {
      result.push({ ...node, children: joined(node.children) });
    } else {
      result.push(node);
    }
  }
  return result;
}

function tidy(blocks: RichBlock[]): RichBlock[] {
  return blocks.map((block) => {
    switch (block.kind) {
      case "paragraph":
      case "heading":
        return { ...block, children: joined(block.children) };
      case "list":
        return { ...block, items: block.items.map(joined) };
      case "quote":
        return { ...block, children: tidy(block.children) };
      case "table":
        return { ...block, rows: block.rows.map((row) => row.map(joined)) };
      default:
        return block;
    }
  });
}

function addresses(blocks: RichBlock[]): {
  links: string[];
  pictures: string[];
} {
  const links: string[] = [];
  const pictures: string[] = [];
  const inline = (nodes: RichInline[]) => {
    for (const node of nodes) {
      if (node.kind === "link") links.push(node.url);
      if (node.kind === "image") pictures.push(node.url);
      if ("children" in node) inline(node.children);
    }
  };
  const walk = (nodes: RichBlock[]) => {
    for (const node of nodes) {
      switch (node.kind) {
        case "paragraph":
        case "heading":
          inline(node.children);
          break;
        case "list":
          node.items.forEach(inline);
          break;
        case "quote":
          walk(node.children);
          break;
        case "table":
          node.rows.forEach((row) => row.forEach(inline));
          break;
      }
    }
  };
  walk(blocks);
  return { links, pictures };
}

const LINKS: [string | null | undefined, ContentSite, string | null][] = [
  [
    "/linkout?remoteUrl=https%253a%252f%252fgithub.com%252fa%252fb",
    "curseforge",
    "https://github.com/a/b",
  ],
  [
    "/linkout?remoteUrl=https%3a%2f%2fgithub.com%2fa%2fb",
    "curseforge",
    "https://github.com/a/b",
  ],
  [
    "https://www.curseforge.com/linkout?remoteUrl=https%253a%252f%252fdiscord.gg%252fabc",
    "curseforge",
    "https://discord.gg/abc",
  ],
  [
    "/linkout?remoteUrl=https%253a%252f%252fexample.com%252fa%253fb%253d1%2526c%253d2",
    "curseforge",
    "https://example.com/a?b=1&c=2",
  ],
  ["/linkout?remoteUrl=javascript%253aalert(1)", "curseforge", null],
  ["/linkout?remoteUrl=http%253a%252f%252fexample.com", "curseforge", null],
  ["/linkout?remoteUrl=%25E0%25A4%25A", "curseforge", null],
  ["/linkout?remoteUrl=", "curseforge", null],
  ["/linkout?other=1", "curseforge", null],
  [
    "/minecraft/mc-mods/jei",
    "curseforge",
    "https://www.curseforge.com/minecraft/mc-mods/jei",
  ],
  ["/mod/sodium", "modrinth", "https://modrinth.com/mod/sodium"],
  ["//example.com/page", "curseforge", "https://example.com/page"],
  ["/\\evil.example", "curseforge", null],
  ["https://example.com/a", "modrinth", "https://example.com/a"],
  ["  https://example.com/a  ", "modrinth", "https://example.com/a"],
  ["http://example.com", "curseforge", null],
  ["javascript:alert(1)", "curseforge", null],
  ["JAVASCRIPT:alert(1)", "curseforge", null],
  ["data:text/html,<script>alert(1)</script>", "curseforge", null],
  ["file:///C:/Windows/System32/calc.exe", "curseforge", null],
  ["mailto:a@b.c", "modrinth", null],
  ["#anchor", "modrinth", null],
  ["relative/path", "modrinth", null],
  ["https://user@example.com/", "modrinth", null],
  ["https://example.com/a b", "modrinth", null],
  ['https://example.com/"x', "modrinth", null],
  ["", "modrinth", null],
  [null, "modrinth", null],
  [undefined, "modrinth", null],
];

const PICTURES: [string | null | undefined, string | null][] = [
  [
    "https://cdn.modrinth.com/data/a/b.png",
    "https://cdn.modrinth.com/data/a/b.png",
  ],
  [
    "https://media.forgecdn.net/attachments/1/2/c.png",
    "https://media.forgecdn.net/attachments/1/2/c.png",
  ],
  [" https://cdn.modrinth.com/x.webp ", "https://cdn.modrinth.com/x.webp"],
  ["https://evil.media.forgecdn.net/c.png", null],
  ["https://media.forgecdn.net.evil.example/c.png", null],
  ["https://media.forgecdn.net@evil.example/c.png", null],
  ["https://media.forgecdn.net:8443/c.png", null],
  ["https://i.imgur.com/a.png", null],
  ["http://media.forgecdn.net/c.png", null],
  ["//media.forgecdn.net/c.png", null],
  ["data:image/png;base64,AAAA", null],
  ["javascript:alert(1)", null],
  ["", null],
  [null, null],
  [undefined, null],
];

const HTML: [string, string, RichBlock[]][] = [
  [
    "drops script and style",
    "<p>Hello <script>alert(1)</script>world</p><style>p{}</style>",
    [paragraph(text("Hello world"))],
  ],
  [
    "drops forms, media, vector pictures and embedded objects",
    '<p>kept</p><svg onload="alert(1)"><text>x</text></svg><form><input value="x"><button>go</button></form><object data="x"></object><embed src="x"><video src="x"></video><audio src="x"></audio><textarea>ta</textarea><select><option>o</option></select><noscript>ns</noscript><template>tp</template>',
    [paragraph(text("kept"))],
  ],
  [
    "turns an iframe into a link to its page",
    '<iframe src="https://www.youtube.com/embed/abc"></iframe>',
    [
      paragraph(
        link(
          "https://www.youtube.com/embed/abc",
          text("Embedded page on www.youtube.com"),
        ),
      ),
    ],
  ],
  [
    "drops an iframe that is not a web page",
    '<iframe src="javascript:alert(1)"></iframe><iframe src="http://example.com"></iframe><iframe srcdoc="<p>x</p>"></iframe>',
    [],
  ],
  [
    "drops a picture from another host and carries no attributes over",
    '<p><img src="https://i.imgur.com/a.png" alt="x"><img src="https://media.forgecdn.net/a.png" alt="ok" onerror="alert(1)"></p>',
    [paragraph(image("https://media.forgecdn.net/a.png", "ok"))],
  ],
  [
    "takes a picture address from src only",
    '<p><img srcset="https://media.forgecdn.net/a.png 1x" data-src="https://media.forgecdn.net/b.png"><img src="//media.forgecdn.net/c.png"></p>',
    [],
  ],
  [
    "resolves a linkout and a relative link, keeps the text of a refused one",
    '<p><a href="/linkout?remoteUrl=https%253a%252f%252fgithub.com%252fa">GitHub</a> and <a href="javascript:alert(1)">bad</a> and <a href="/minecraft/mc-mods/jei" onclick="x()" style="color:red">JEI</a></p>',
    [
      paragraph(
        link("https://github.com/a", text("GitHub")),
        text(" and bad and "),
        link("https://www.curseforge.com/minecraft/mc-mods/jei", text("JEI")),
      ),
    ],
  ],
  [
    "ignores a base element",
    '<base href="https://evil.example/"><p><a href="/x">relative</a></p>',
    [paragraph(link("https://www.curseforge.com/x", text("relative")))],
  ],
  [
    "drops a link with nothing to show",
    '<p><a href="https://example.com">  </a>x</p>',
    [paragraph(text("x"))],
  ],
  [
    "keeps a linked picture as a link around it",
    '<p><a href="https://example.com"><img src="https://media.forgecdn.net/a.png"></a></p>',
    [
      paragraph(
        link("https://example.com", image("https://media.forgecdn.net/a.png")),
      ),
    ],
  ],
  [
    "puts a nested list on lines of its list item",
    "<ul><li>One<ul><li>Inner a</li><li>Inner b</li></ul></li><li>Two</li></ul>",
    [
      bullets(
        [text("One"), br, text("Inner a"), br, text("Inner b")],
        [text("Two")],
      ),
    ],
  ],
  [
    "puts paragraphs inside a list item on lines",
    "<ol><li><p>First</p><p>Second</p></li></ol>",
    [numbers([text("First"), br, text("Second")])],
  ],
  [
    "puts blocks inside a table cell on lines",
    "<table><tr><th>Name</th><th>Value</th></tr><tr><td><p>One</p><p>Two</p></td><td><ul><li>a</li><li>b</li></ul></td></tr></table>",
    [
      table(
        [[text("Name")], [text("Value")]],
        [
          [text("One"), br, text("Two")],
          [text("a"), br, text("b")],
        ],
      ),
    ],
  ],
  [
    "reads the rows of a table with sections",
    "<table><thead><tr><th>H</th></tr></thead><tbody><tr><td>B</td></tr></tbody></table>",
    [table([[text("H")]], [[text("B")]])],
  ],
  [
    "keeps heading levels",
    "<h1>One</h1><h2>Two</h2><h3>Three <em>x</em></h3><h6>Six</h6>",
    [
      heading(1, text("One")),
      heading(2, text("Two")),
      heading(3, text("Three "), emphasis(text("x"))),
      heading(6, text("Six")),
    ],
  ],
  [
    "keeps a link inside a heading",
    '<h2><a href="https://example.com">Linked</a></h2>',
    [heading(2, link("https://example.com", text("Linked")))],
  ],
  [
    "keeps angle brackets in pre",
    "<pre>if (a &lt; b &amp;&amp; c &gt; d) {\n  return &lt;div&gt;;\n}</pre>",
    [codeBlock("if (a < b && c > d) {\n  return <div>;\n}")],
  ],
  [
    "keeps the indentation of pre and drops the blank lines around it",
    "<pre><code>\n\nfirst\n\tsecond\n\n</code></pre>",
    [codeBlock("first\n\tsecond")],
  ],
  [
    "decodes entities",
    "<p>Tom &amp; Jerry &lt;3 &quot;q&quot; &#169; &#x2603;</p>",
    [paragraph(text('Tom & Jerry <3 "q" © ☃'))],
  ],
  [
    "keeps bold, italic and code",
    "<p><strong>Bold <em>both</em></strong> <code>&lt;tag&gt;</code> <kbd>Ctrl</kbd></p>",
    [
      paragraph(
        strong(text("Bold "), emphasis(text("both"))),
        text(" "),
        code("<tag>"),
        text(" "),
        code("Ctrl"),
      ),
    ],
  ],
  [
    "keeps the blocks of a quote",
    "<blockquote><p>Quoted</p><ul><li>x</li></ul></blockquote>",
    [quote(paragraph(text("Quoted")), bullets([text("x")]))],
  ],
  [
    "collapses line breaks and reads a rule and a div",
    "<p>One<br><br><br>Two</p><hr><div>Three</div>",
    [paragraph(text("One"), br, text("Two")), rule, paragraph(text("Three"))],
  ],
  [
    "reads text outside any block and drops style and handlers",
    'Loose text <b>bold</b><p style="text-align:center" onclick="x()">Para</p>',
    [
      paragraph(text("Loose text "), strong(text("bold"))),
      paragraph(text("Para")),
    ],
  ],
  [
    "leaves nothing of empty blocks",
    "<p>   </p><p>&nbsp;</p><ul><li></li></ul><p><em></em><strong>  </strong></p>",
    [],
  ],
  [
    "drops comments",
    "<p>before</p><!-- <p>hidden</p> --><p>after</p>",
    [paragraph(text("before")), paragraph(text("after"))],
  ],
  ["reads nothing from nothing", "", []],
];

const MARKDOWN: [string, string, RichBlock[]][] = [
  [
    "keeps angle brackets in fenced code",
    "```java\nList<String> a = new ArrayList<>();\n<script>x</script>\n```",
    [codeBlock("List<String> a = new ArrayList<>();\n<script>x</script>")],
  ],
  [
    "reads a fence of tildes",
    "~~~\n<b>raw</b>\n~~~",
    [codeBlock("<b>raw</b>")],
  ],
  [
    "runs an unclosed fence to the end",
    "```\nunclosed <b>",
    [codeBlock("unclosed <b>")],
  ],
  [
    "keeps angle brackets and entities in inline code",
    "Use `<br>` and `a &amp; b` here",
    [
      paragraph(
        text("Use "),
        code("<br>"),
        text(" and "),
        code("a &amp; b"),
        text(" here"),
      ),
    ],
  ],
  [
    "leaves nothing of a picture over http",
    "Before ![alt](http://example.com/a.png) after",
    [paragraph(text("Before  after"))],
  ],
  [
    "leaves nothing of a picture from another host",
    "![alt](https://i.imgur.com/a.png)",
    [],
  ],
  [
    "reads a picture with a title",
    '![logo](https://cdn.modrinth.com/data/a/logo.png "Title")',
    [paragraph(image("https://cdn.modrinth.com/data/a/logo.png", "logo"))],
  ],
  [
    "keeps the text of a link that is not a web address",
    "See [the wiki](/wiki), [docs](docs/readme.md), [mail](mailto:a@b.c) and [js](javascript:alert(1)).",
    [paragraph(text("See the wiki, docs, mail and js."))],
  ],
  [
    "keeps the picture of a linked picture",
    "[![badge](https://cdn.modrinth.com/badge.png)](https://example.com)",
    [paragraph(image("https://cdn.modrinth.com/badge.png", "badge"))],
  ],
  [
    "leaves nothing of a linked picture from another host",
    "[![badge](https://img.shields.io/badge.svg)](https://example.com)",
    [],
  ],
  [
    "keeps heading levels",
    "# One\n## Two\n### Three\n#### Four\n##### Five\n###### Six\n####### Seven",
    [
      heading(1, text("One")),
      heading(2, text("Two")),
      heading(3, text("Three")),
      heading(4, text("Four")),
      heading(5, text("Five")),
      heading(6, text("Six")),
      paragraph(text("####### Seven")),
    ],
  ],
  [
    "reads a closed heading and the marks inside a heading",
    "## Closed ##\n#### Deep *em* `code`",
    [
      heading(2, text("Closed")),
      heading(4, text("Deep "), emphasis(text("em")), text(" "), code("code")),
    ],
  ],
  [
    "reads the blocks of a quote",
    "> quoted line\n> second\n>\n> - item",
    [quote(paragraph(text("quoted line\nsecond")), bullets([text("item")]))],
  ],
  [
    "nests a quote in a quote",
    "> outer\n> > inner",
    [quote(paragraph(text("outer")), quote(paragraph(text("inner"))))],
  ],
  [
    "decodes an entity inside a quote once",
    "> use &amp;lt;br&amp;gt; and &lt;br&gt;",
    [quote(paragraph(text("use &lt;br&gt; and <br>")))],
  ],
  [
    "reads a table",
    "| A | B |\n| --- | :-: |\n| 1 | **2** |\n| [x](https://example.com) | `c` |\nafter",
    [
      table(
        [[text("A")], [text("B")]],
        [[text("1")], [strong(text("2"))]],
        [[link("https://example.com", text("x"))], [code("c")]],
      ),
      paragraph(text("after")),
    ],
  ],
  [
    "filters pictures and links inside table cells",
    "| ![p](https://cdn.modrinth.com/a.png) | ![q](https://evil.example/a.png) |\n|---|---|\n| [l](https://example.com) | [r](/relative) |",
    [
      table(
        [[image("https://cdn.modrinth.com/a.png", "p")], []],
        [[link("https://example.com", text("l"))], [text("r")]],
      ),
    ],
  ],
  [
    "reads rows without a rule under them as text",
    "| A | B |\n| 1 | 2 |",
    [paragraph(text("| A | B |\n| 1 | 2 |"))],
  ],
  [
    "reduces inline HTML to its text",
    'Text <b>bold</b> <span style="color:red">red</span> <script>alert(1)</script> end',
    [paragraph(text("Text bold red  end"))],
  ],
  [
    "reads an HTML picture and an HTML link",
    '<img src="https://cdn.modrinth.com/a.png" alt="pic" width="100"> and <a href="https://example.com" onclick="x()">link</a>',
    [
      paragraph(
        image("https://cdn.modrinth.com/a.png", "pic"),
        text(" and "),
        link("https://example.com", text("link")),
      ),
    ],
  ],
  [
    "leaves nothing of an HTML picture from another host",
    '<img src="https://evil.example/a.png" onerror="alert(1)">',
    [],
  ],
  [
    "keeps the text of an HTML link that is not a web address",
    '<a href="javascript:alert(1)">click</a>',
    [paragraph(text("click"))],
  ],
  [
    "keeps the picture of an HTML link written over several lines",
    '<a href="https://discord.gg/x">\n  <img src="https://cdn.modrinth.com/a.png" alt="discord">\n</a>',
    [paragraph(image("https://cdn.modrinth.com/a.png", "discord"))],
  ],
  [
    "leaves nothing of an HTML link around a picture from another host",
    '<a href="https://discord.gg/x">\n  <img src="https://img.shields.io/a.svg" alt="discord">\n</a>',
    [],
  ],
  [
    "keeps the picture of an HTML link written over several lines of a quote",
    '> <a href="https://discord.gg/x">\n>   <img src="https://cdn.modrinth.com/a.png" alt="discord">\n> </a>',
    [quote(paragraph(image("https://cdn.modrinth.com/a.png", "discord")))],
  ],
  [
    "reduces a link with an unclosed bracket in its address to its label",
    "[docs](docs/a(b.md) more (note), [x](javascript:a(b(c))) end",
    [paragraph(text("docs more (note), x)) end"))],
  ],
  [
    "reads HTML blocks as blocks",
    "<center>\n<h1>Title</h1>\n<p>Body</p>\n</center>",
    [heading(1, text("Title")), paragraph(text("Body"))],
  ],
  [
    "drops an HTML comment",
    "<!-- hidden -->visible",
    [paragraph(text("visible"))],
  ],
  [
    "keeps escaped HTML as text",
    "&lt;img src=x onerror=alert(1)&gt;",
    [paragraph(text("<img src=x onerror=alert(1)>"))],
  ],
  [
    "decodes entities and keeps an unknown one",
    "a &lt;script&gt; b &amp; c &#35; &#x41; &unknown;",
    [paragraph(text("a <script> b & c # A &unknown;"))],
  ],
  [
    "keeps an entity past the last code point as written",
    "&#1114112; &#x110000; &#99999999999999999999;",
    [paragraph(text("&#1114112; &#x110000; &#99999999999999999999;"))],
  ],
  [
    "reads a bullet list and a numbered list",
    "- one\n* two\n\n1. first\n2) second",
    [
      bullets([text("one")], [text("two")]),
      numbers([text("first")], [text("second")]),
    ],
  ],
  [
    "keeps a numbered list with blank lines between its items as one list",
    "1. a\n\n2. b\n\n3. c\n\nafter",
    [numbers([text("a")], [text("b")], [text("c")]), paragraph(text("after"))],
  ],
  ["reads rules", "---\n***\n___", [rule, rule, rule]],
  [
    "reads bold, italic, a link and a bare address",
    "**bold** *em* _em_ [link](https://example.com) https://bare.example.com/x.",
    [
      paragraph(
        strong(text("bold")),
        text(" "),
        emphasis(text("em")),
        text(" "),
        emphasis(text("em")),
        text(" "),
        link("https://example.com", text("link")),
        text(" "),
        link("https://bare.example.com/x", text("https://bare.example.com/x")),
        text("."),
      ),
    ],
  ],
  [
    "reads an address in angle brackets as a link",
    "Join <https://discord.gg/xyz> now",
    [
      paragraph(
        text("Join "),
        link("https://discord.gg/xyz", text("https://discord.gg/xyz")),
        text(" now"),
      ),
    ],
  ],
  [
    "ends an address in angle brackets at the bracket",
    "<https://example.com>text, <https://en.wikipedia.org/wiki/Foo_(bar)>.",
    [
      paragraph(
        link("https://example.com", text("https://example.com")),
        text("text, "),
        link(
          "https://en.wikipedia.org/wiki/Foo_(bar)",
          text("https://en.wikipedia.org/wiki/Foo_(bar)"),
        ),
        text("."),
      ),
    ],
  ],
  [
    "keeps an address in angle brackets that is not a web address as text",
    "Old <http://example.com> and <mailto:a@b.c>",
    [paragraph(text("Old http://example.com and mailto:a@b.c"))],
  ],
  [
    "keeps an address and a picture inside inline code as code",
    "`<https://example.com>` and `![a](https://cdn.modrinth.com/a.png)`",
    [
      paragraph(
        code("<https://example.com>"),
        text(" and "),
        code("![a](https://cdn.modrinth.com/a.png)"),
      ),
    ],
  ],
  [
    "keeps line ends inside a paragraph and splits on a blank line",
    "line one\nline two\n\nnext",
    [paragraph(text("line one\nline two")), paragraph(text("next"))],
  ],
  [
    "reads Windows line ends",
    "win\r\nlines\r\n\r\nnext",
    [paragraph(text("win\nlines")), paragraph(text("next"))],
  ],
  [
    "leaves underscores inside a word and a star between numbers alone",
    "snake_case_word and file_name.txt, 2 * 3 * 4, but _this_ and *this*",
    [
      paragraph(
        text("snake_case_word and file_name.txt, 2 * 3 * 4, but "),
        emphasis(text("this")),
        text(" and "),
        emphasis(text("this")),
      ),
    ],
  ],
  [
    "starts a list right after a line of text, and a new one when its kind changes",
    "Fixed:\n- one\n1. first\n- two\nafter",
    [
      paragraph(text("Fixed:")),
      bullets([text("one")]),
      numbers([text("first")]),
      bullets([text("two")]),
      paragraph(text("after")),
    ],
  ],
  [
    "reads the marks inside a list item and inside the text of a link",
    "- `code`, **bold with `code`** and [a **bold** link](https://example.com/page)",
    [
      bullets([
        code("code"),
        text(", "),
        strong(text("bold with "), code("code")),
        text(" and "),
        link(
          "https://example.com/page",
          text("a "),
          strong(text("bold")),
          text(" link"),
        ),
      ]),
    ],
  ],
  [
    "keeps bold that runs over a line end",
    "**Bold across\ntwo lines** then text",
    [paragraph(strong(text("Bold across\ntwo lines")), text(" then text"))],
  ],
  [
    "starts a link at the last open bracket before its label ends",
    "[a [b](https://example.com/b) and [c [![d](https://cdn.modrinth.com/d.png)](https://example.com/d)",
    [
      paragraph(
        text("[a "),
        link("https://example.com/b", text("b")),
        text(" and [c "),
        image("https://cdn.modrinth.com/d.png", "d"),
      ),
    ],
  ],
  [
    "closes bold at the first pair of stars that can close it",
    "**a **b** c**",
    [paragraph(text("**a "), strong(text("b")), text(" c**"))],
  ],
  ["reads nothing from nothing", "", []],
];

const HOSTILE = [
  '<a href="javascript:alert(1)">x</a>',
  '<a href="JaVaScRiPt:alert(1)">x</a>',
  '<a href=" javascript:alert(1)">x</a>',
  '<a href="java&#9;script:alert(1)">x</a>',
  '<a href="data:text/html,<script>alert(1)</script>">x</a>',
  '<a href="vbscript:msgbox(1)">x</a>',
  '<a href="http://example.com">x</a>',
  '<a href="file:///C:/Windows/System32/calc.exe">x</a>',
  '<a href="https://example.com/&quot;onmouseover=alert(1)">x</a>',
  '<a href="/linkout?remoteUrl=javascript%253aalert(1)">x</a>',
  '<a href="/linkout?remoteUrl=file%253a%252f%252f%252fC%253a%252fx.exe">x</a>',
  '<a href="/\\evil.example/">x</a>',
  '<a href="//evil.example\\@www.curseforge.com/">x</a>',
  '<img src="https://evil.example/a.png">',
  '<img src="https://media.forgecdn.net.evil.example/a.png">',
  '<img src="https://media.forgecdn.net@evil.example/a.png">',
  '<img src="data:image/svg+xml,<svg onload=alert(1)>">',
  '<img src="x" onerror="alert(1)">',
  '<iframe src="javascript:alert(1)"></iframe>',
  '<iframe srcdoc="<script>alert(1)</script>"></iframe>',
  '<svg><a xlink:href="javascript:alert(1)"><text>x</text></a></svg>',
  '<math><a xlink:href="javascript:alert(1)">x</a></math>',
  '<form action="https://evil.example"><button formaction="javascript:alert(1)">x</button></form>',
  "<scr<script>ipt>alert(1)</scr</script>ipt>",
  "[x](javascript:alert(1))",
  "[x](data:text/html;base64,AAAA)",
  "![x](javascript:alert(1))",
  "![x](https://evil.example/a.png)",
  "[![x](https://evil.example/a.png)](javascript:alert(1))",
  "<javascript:alert(1)>",
  'https://evil.example/"onmouseover="alert(1)',
  '[x](https://example.com"onmouseover="alert(1))',
  "> [x](javascript:alert(1))",
  "| [x](javascript:alert(1)) |\n|---|\n| ![x](https://evil.example/a.png) |",
];

const LONGEST_BODY = 4 * 65_536;
const QUICK_PARSE_MS = 500;

function repeated(unit: string, before = "", after = ""): string {
  return before + unit.repeat(LONGEST_BODY / unit.length) + after;
}

const SLOW_SHAPES: [string, RichFormat, string][] = [
  ["unclosed comments", "markdown", repeated("<!--")],
  ["unclosed HTML links", "markdown", repeated("<a>x")],
  ["unclosed scripts", "markdown", repeated("<script>")],
  ["unclosed HTML headings", "markdown", repeated("<h1>")],
  ["tags that never end", "markdown", repeated("<a")],
  [
    "tags before a line break that ends",
    "markdown",
    repeated("<p<br", "", ">"),
  ],
  [
    "line ends inside an HTML link",
    "markdown",
    repeated("\n", "<a href=https://x>", "y</a>"),
  ],
  ["a table rule of spaces", "markdown", repeated(" ", "|a|\n|", "x")],
  ["a heading of spaces", "markdown", repeated(" ", "# a", "b#")],
  ["a paragraph of spaces", "markdown", repeated(" ", "a", "b")],
  ["unclosed link addresses", "markdown", repeated("[a](")],
  ["unclosed picture addresses", "markdown", repeated("![a](")],
  [
    "picture addresses before one space",
    "markdown",
    repeated("![a](x", "", " "),
  ],
  ["linked pictures before one end", "markdown", repeated("[![a](", "", ")")],
  [
    "linked picture addresses before one end",
    "markdown",
    repeated("[![a](x", "", ")"),
  ],
  ["open brackets", "markdown", repeated("[")],
  ["unclosed bold", "markdown", repeated("**a ")],
  ["preformatted text of spaces", "html", repeated(" ", "<pre>a", "b</pre>")],
];

const FORMATS: RichFormat[] = ["html", "markdown"];
const SITES: ContentSite[] = ["curseforge", "modrinth"];
const PICTURE_PREFIXES = [
  "https://cdn.modrinth.com/",
  "https://media.forgecdn.net/",
];

describe("formatOf", () => {
  test("CurseForge writes HTML, Modrinth and every other source Markdown", () => {
    expect(formatOf("curseforge")).toBe("html");
    expect(formatOf("modrinth")).toBe("markdown");
    expect(formatOf("hangar")).toBe("markdown");
  });
});

describe("linkUrl", () => {
  test.each(LINKS)("%j on %s gives %j", (raw, site, expected) => {
    expect(linkUrl(raw, site)).toBe(expected);
  });
});

describe("pictureUrl", () => {
  test.each(PICTURES)("%j gives %j", (raw, expected) => {
    expect(pictureUrl(raw)).toBe(expected);
  });
});

describe("parseRichText on CurseForge HTML", () => {
  test.each(HTML)("%s", (_, source, expected) => {
    expect(tidy(parseRichText(source, "html", "curseforge"))).toEqual(expected);
  });
});

describe("parseRichText on Modrinth Markdown", () => {
  test.each(MARKDOWN)("%s", (_, source, expected) => {
    expect(tidy(parseRichText(source, "markdown", "modrinth"))).toEqual(
      expected,
    );
  });

  test("nests a quote eight deep and no further", () => {
    let blocks = parseRichText(
      `${">".repeat(5000)}deep`,
      "markdown",
      "modrinth",
    );
    let depth = 0;
    for (;;) {
      const first = blocks[0];
      if (first?.kind !== "quote") break;
      depth += 1;
      blocks = first.children;
    }
    expect(depth).toBe(8);
    expect(blocks).toEqual([paragraph(text(`${">".repeat(4992)}deep`))]);
  });
});

describe("parseRichText on text built to be slow", () => {
  test.each(SLOW_SHAPES)("reads %s quickly", (_, format, source) => {
    const started = performance.now();
    parseRichText(source, format, "modrinth");
    expect(performance.now() - started).toBeLessThan(QUICK_PARSE_MS);
  });
});

describe("parseRichText on hostile markup", () => {
  test.each(HOSTILE)("%s", (source) => {
    for (const format of FORMATS) {
      for (const site of SITES) {
        const { links, pictures } = addresses(
          parseRichText(source, format, site),
        );
        for (const url of links) expect(isWebLink(url)).toBe(true);
        for (const url of pictures) {
          expect(
            PICTURE_PREFIXES.some((prefix) => url.startsWith(prefix)),
          ).toBe(true);
        }
      }
    }
  });
});
