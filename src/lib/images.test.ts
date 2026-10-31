import { expect, test } from "vitest";
import { bytesOfDataUrl, mayMove } from "./images";

test("bytesOfDataUrl decodes the type and the bytes of a base64 data URL", () => {
  const { type, bytes } = bytesOfDataUrl("data:image/png;base64,iVBORw0KGgo=");
  expect(type).toBe("image/png");
  expect([...bytes]).toEqual([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
});

test("bytesOfDataUrl refuses anything but a base64 data URL", () => {
  expect(() => bytesOfDataUrl("http://example.com/a.png")).toThrow();
  expect(() => bytesOfDataUrl("data:text/plain,hello")).toThrow();
});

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
