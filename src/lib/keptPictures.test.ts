import { describe, expect, it } from "vitest";
import { pictureKeeper } from "@/lib/keptPictures";

const urlOf = (name: string) => `http://shot.localhost/?name=${name}.png`;

describe("pictureKeeper", () => {
  it("lets the oldest picture go once it holds its most", () => {
    const pictures = pictureKeeper();
    pictures.keep(urlOf("first"), 2);
    pictures.keep(urlOf("second"), 2);
    pictures.keep(urlOf("third"), 2);

    expect(pictures.has(urlOf("first"))).toBe(false);
    expect(pictures.has(urlOf("second"))).toBe(true);
    expect(pictures.has(urlOf("third"))).toBe(true);
  });

  it("counts a picture shown again as the newest", () => {
    const pictures = pictureKeeper();
    pictures.keep(urlOf("first"), 2);
    pictures.keep(urlOf("second"), 2);
    pictures.keep(urlOf("first"), 2);
    pictures.keep(urlOf("third"), 2);

    expect(pictures.has(urlOf("first"))).toBe(true);
    expect(pictures.has(urlOf("second"))).toBe(false);
  });

  it("lets go of more than one picture when it may hold fewer", () => {
    const pictures = pictureKeeper();
    pictures.keep(urlOf("first"), 3);
    pictures.keep(urlOf("second"), 3);
    pictures.keep(urlOf("third"), 3);
    pictures.keep(urlOf("fourth"), 1);

    expect(pictures.has(urlOf("first"))).toBe(false);
    expect(pictures.has(urlOf("second"))).toBe(false);
    expect(pictures.has(urlOf("third"))).toBe(false);
    expect(pictures.has(urlOf("fourth"))).toBe(true);
  });

  it("knows nothing it was not given", () => {
    expect(pictureKeeper().has(urlOf("first"))).toBe(false);
  });
});
