import { expect, test } from "vitest";
import { mayMove } from "./images";

const BASE = "http://localhost:1420/";

const PICTURES: [string, boolean][] = [
  [
    "logo://localhost/?instance=a&path=mods%2Fx.jar&entry=assets%2Fx%2Ficon.webp",
    true,
  ],
  ["http://logo.localhost/?instance=a&path=mods%2Fx.jar&entry=logo.gif", true],
  [
    "http://logo.localhost/?instance=a&path=resourcepacks%2Fp.zip&entry=pack.png",
    false,
  ],
  ["http://logo.localhost/?entry=logo.webp&instance=a&path=mods%2Fx.jar", true],
  ["https://cdn.modrinth.com/data/abc/def_96.webp", true],
  ["https://media.forgecdn.net/x.GIF?w=64", true],
  ["https://media.forgecdn.net/x.gif#top", true],
  ["https://media.forgecdn.net/avatars/thumbnails/1/2/64/64/x.png", false],
  ["https://cdn.example/x.webp.png", false],
  ["/assets/icon-abc123.png", false],
  ["/assets/modpack-createrington-abc123.webp", true],
  ["data:image/png;base64,AAAA", false],
  ["http://[bad", false],
];

test.each(PICTURES)("%s may move: %s", (src, moves) => {
  expect(mayMove(src, BASE)).toBe(moves);
});
