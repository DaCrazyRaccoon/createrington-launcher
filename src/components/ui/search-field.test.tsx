import { useState } from "react";
import { screen } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import { SearchField } from "@/components/ui/search-field";
import { renderWith } from "@/test/render";

interface Setup {
  first?: string;
  disabled?: boolean;
  onSubmit?: () => void;
}

function Searching({ first = "", disabled, onSubmit }: Setup) {
  const [text, setText] = useState(first);
  return (
    <>
      <button type="button">Elsewhere</button>
      <SearchField
        value={text}
        label="Search the mods"
        placeholder="Search mods"
        disabled={disabled}
        onChange={setText}
        onSubmit={onSubmit}
      />
    </>
  );
}

function field(): HTMLInputElement {
  return screen.getByRole<HTMLInputElement>("textbox", {
    name: "Search the mods",
  });
}

describe("SearchField", () => {
  test("hands on what is typed and offers to clear it only once there is text", async () => {
    const { user } = renderWith(<Searching />);
    expect(screen.queryByRole("button", { name: "Clear search" })).toBeNull();
    expect(field().placeholder).toBe("Search mods");

    await user.type(field(), "sodium");

    expect(field().value).toBe("sodium");
    expect(screen.getByRole("button", { name: "Clear search" })).toBeTruthy();
  });

  test("clearing empties the field and puts the cursor back in it", async () => {
    const { user } = renderWith(<Searching first="sodium" />);
    screen.getByRole("button", { name: "Elsewhere" }).focus();

    await user.click(screen.getByRole("button", { name: "Clear search" }));

    expect(field().value).toBe("");
    expect(document.activeElement).toBe(field());
    expect(screen.queryByRole("button", { name: "Clear search" })).toBeNull();
  });

  test("submits on Enter and on no other key", async () => {
    const onSubmit = vi.fn();
    const { user } = renderWith(<Searching onSubmit={onSubmit} />);

    await user.type(field(), "so");
    expect(onSubmit).not.toHaveBeenCalled();
    await user.keyboard("{Enter}");

    expect(onSubmit).toHaveBeenCalledOnce();
  });

  test("a disabled field keeps its text and cannot be cleared", () => {
    renderWith(<Searching first="sodium" disabled />);

    expect(field().disabled).toBe(true);
    expect(field().value).toBe("sodium");
    expect(screen.queryByRole("button", { name: "Clear search" })).toBeNull();
  });
});
