import { act, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { Announcer } from "@/components/announcer";
import { announce } from "@/lib/announce";
import { renderWith } from "@/test/render";

function region(): HTMLElement {
  return screen.getByRole("status");
}

test("reads out what the launcher announces, politely and as a whole", () => {
  renderWith(<Announcer />);

  act(() => announce("Installing, 40 percent"));

  expect(region().textContent).toBe("Installing, 40 percent");
  expect(region().getAttribute("aria-live")).toBe("polite");
  expect(region().getAttribute("aria-atomic")).toBe("true");
});

test("replaces the line with the next one", () => {
  renderWith(<Announcer />);

  act(() => announce("Checking"));
  act(() => announce("Downloading"));

  expect(region().textContent).toBe("Downloading");
});

test("puts a repeated line in again, so that it is read out a second time", () => {
  renderWith(<Announcer />);
  act(() => announce("Finish signing in in your browser."));
  const first = region().firstElementChild;

  act(() => announce("Finish signing in in your browser."));

  expect(region().textContent).toBe("Finish signing in in your browser.");
  expect(region().firstElementChild).not.toBe(first);
});

test("says nothing after an empty announcement", () => {
  renderWith(<Announcer />);
  act(() => announce("Checking"));

  act(() => announce(""));

  expect(region().childElementCount).toBe(0);
});
