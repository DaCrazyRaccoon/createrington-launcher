import { StrictMode } from "react";
import { expect, test } from "vitest";
import { TilePicture } from "@/components/ui/tile-grid";
import { renderWith } from "@/test/render";

const FIRST = "http://shot.localhost/?name=first.png";
const SECOND = "http://shot.localhost/?name=second.png";

function pictureIn(container: HTMLElement) {
  const picture = container.querySelector("img");
  if (!picture) throw new Error("The tile drew no picture");
  return picture;
}

test("a picture still asks for its address after strict mode attached it twice", () => {
  const { container } = renderWith(
    <StrictMode>
      <TilePicture src={FIRST} />
    </StrictMode>,
  );

  expect(pictureIn(container).getAttribute("src")).toBe(FIRST);
});

test("a picture asks for its new address when the address changes", () => {
  const { container, rerender } = renderWith(
    <StrictMode>
      <TilePicture src={FIRST} />
    </StrictMode>,
  );

  rerender(
    <StrictMode>
      <TilePicture src={SECOND} />
    </StrictMode>,
  );

  expect(pictureIn(container).getAttribute("src")).toBe(SECOND);
});

test("a picture that leaves before it arrived stops asking", () => {
  const { container, unmount } = renderWith(
    <StrictMode>
      <TilePicture src={FIRST} />
    </StrictMode>,
  );
  const picture = pictureIn(container);

  unmount();

  expect(picture.hasAttribute("src")).toBe(false);
});
