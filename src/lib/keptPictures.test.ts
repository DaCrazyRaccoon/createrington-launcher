import { describe, expect, it } from "vitest";
import { pictureKeeper } from "@/lib/keptPictures";

const urlOf = (name: string) => `http://shot.localhost/?name=${name}.png`;

describe("pictureKeeper", () => {
  it("lets the oldest picture go once it holds its most", () => {
    const pictures = pictureKeeper();
    pictures.keep(urlOf("first"), 2);
    pictures.keep(urlOf("second"), 2);
    pictures.keep(urlOf("third"), 2);

    expect(pictures.holds(urlOf("first"))).toBe(false);
    expect(pictures.holds(urlOf("second"))).toBe(true);
    expect(pictures.holds(urlOf("third"))).toBe(true);
  });

  it("counts a picture shown again as the newest", () => {
    const pictures = pictureKeeper();
    pictures.keep(urlOf("first"), 2);
    pictures.keep(urlOf("second"), 2);
    pictures.keep(urlOf("first"), 2);
    pictures.keep(urlOf("third"), 2);

    expect(pictures.holds(urlOf("first"))).toBe(true);
    expect(pictures.holds(urlOf("second"))).toBe(false);
  });

  it("lets go of more than one picture when it may hold fewer", () => {
    const pictures = pictureKeeper();
    pictures.keep(urlOf("first"), 3);
    pictures.keep(urlOf("second"), 3);
    pictures.keep(urlOf("third"), 3);
    pictures.keep(urlOf("fourth"), 1);

    expect(pictures.holds(urlOf("first"))).toBe(false);
    expect(pictures.holds(urlOf("second"))).toBe(false);
    expect(pictures.holds(urlOf("third"))).toBe(false);
    expect(pictures.holds(urlOf("fourth"))).toBe(true);
  });

  it("still knows a picture it let go", () => {
    const pictures = pictureKeeper();
    pictures.keep(urlOf("first"), 1);
    pictures.keep(urlOf("second"), 1);

    expect(pictures.holds(urlOf("first"))).toBe(false);
    expect(pictures.knows(urlOf("first"))).toBe(true);
  });

  it("knows nothing it was not given", () => {
    const pictures = pictureKeeper();

    expect(pictures.holds(urlOf("first"))).toBe(false);
    expect(pictures.knows(urlOf("first"))).toBe(false);
  });
});
