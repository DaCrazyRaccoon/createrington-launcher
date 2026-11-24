import { fireEvent, screen } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import { ContentIcon, PlannedFile, SitePill } from "@/components/content-tiles";
import { sizeLabel } from "@/lib/format";
import { SERVED_FILE } from "@/test/content";
import { renderWith } from "@/test/render";

const FIRST = "https://media.forgecdn.net/jei.png";
const SECOND = "https://cdn.modrinth.com/jei.png";

function picture(container: HTMLElement): HTMLImageElement | null {
  return container.querySelector("img");
}

describe("ContentIcon", () => {
  test("shows the first picture it was given, passing over a missing one", () => {
    const { container } = renderWith(<ContentIcon sources={[null, FIRST]} />);

    expect(picture(container)?.src).toBe(FIRST);
  });

  test("moves on to the next picture when one does not load", () => {
    const { container } = renderWith(<ContentIcon sources={[FIRST, SECOND]} />);
    const first = picture(container);
    if (!first) throw new Error("no picture");

    fireEvent.error(first);

    expect(picture(container)?.src).toBe(SECOND);
  });

  test("ends on the package tile when no picture loads", () => {
    const { container } = renderWith(<ContentIcon sources={[FIRST]} />);
    const only = picture(container);
    if (!only) throw new Error("no picture");

    fireEvent.error(only);

    expect(picture(container)).toBeNull();
    expect(container.querySelector("svg")).not.toBeNull();
  });

  test("is the package tile from the start without any picture", () => {
    const { container } = renderWith(<ContentIcon sources={[null]} />);

    expect(picture(container)).toBeNull();
    expect(container.querySelector("svg")).not.toBeNull();
  });
});

describe("SitePill", () => {
  test("names a site the launcher knows the way the site writes itself", () => {
    renderWith(<SitePill site="curseforge" />);

    expect(screen.getByText("CurseForge")).toBeTruthy();
  });

  test("shows a site it does not know under the name it came with", () => {
    renderWith(<SitePill site="hangar" />);

    expect(screen.getByText("hangar")).toBeTruthy();
  });
});

describe("PlannedFile", () => {
  test("sums the file up with its project, author, site, name and size", () => {
    renderWith(
      <PlannedFile
        project={{ name: "Just Enough Items", author: "mezz", iconUrl: null }}
        file={SERVED_FILE}
      />,
    );

    expect(screen.getByText("Just Enough Items")).toBeTruthy();
    expect(screen.getByText("mezz")).toBeTruthy();
    expect(screen.getByText("CurseForge")).toBeTruthy();
    expect(screen.getByText(SERVED_FILE.fileName)).toBeTruthy();
    expect(screen.getByText(sizeLabel(SERVED_FILE.size))).toBeTruthy();
  });
});
