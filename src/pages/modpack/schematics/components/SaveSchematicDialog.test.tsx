import { screen } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import { renderWith } from "@/test/render";
import { SaveSchematicDialog } from "./SaveSchematicDialog";

interface Shown {
  open?: boolean;
  suggestion?: string;
  busy?: boolean;
}

function renderDialog(first: Shown = {}) {
  const onClose = vi.fn();
  const onSave = vi.fn();
  const dialog = (shown: Shown) => (
    <SaveSchematicDialog
      open={shown.open ?? true}
      file="house.nbt"
      suggestion={shown.suggestion ?? "house (oak)"}
      summary="Spruce Planks to Oak Planks."
      taken={new Set(["house", "tower"])}
      busy={shown.busy ?? false}
      onClose={onClose}
      onSave={onSave}
    />
  );
  const rendered = renderWith(dialog(first));
  return {
    ...rendered,
    onClose,
    onSave,
    show: (shown: Shown) => rendered.rerender(dialog(shown)),
  };
}

function nameField(): HTMLInputElement {
  return screen.getByRole("textbox", { name: "Name" });
}

function button(name: string): HTMLButtonElement {
  return screen.getByRole("button", { name });
}

describe("SaveSchematicDialog", () => {
  test("offers the suggested name for a new schematic next to the original", async () => {
    const { user, onSave } = renderDialog();

    expect(screen.getByText("Spruce Planks to Oak Planks.")).toBeTruthy();
    expect(
      screen.getByText("Next to house.nbt, which stays as it is."),
    ).toBeTruthy();
    expect(nameField().value).toBe("house (oak)");

    await user.click(button("Save"));

    expect(onSave).toHaveBeenCalledWith("house (oak)");
  });

  test("saves under the trimmed name on Enter", async () => {
    const { user, onSave } = renderDialog();

    await user.clear(nameField());
    await user.type(nameField(), "  cottage {Enter}");

    expect(onSave).toHaveBeenCalledWith("cottage");
  });

  test("says what is wrong with a name and saves nothing under it", async () => {
    const { user, onSave } = renderDialog();

    await user.clear(nameField());
    expect(screen.getByText("Give the schematic a name.")).toBeTruthy();
    expect(button("Save").disabled).toBe(true);

    await user.type(nameField(), "a:b{Enter}");
    expect(
      screen.getByText('Leave out / \\ : * ? " < > | and dots at the ends.'),
    ).toBeTruthy();

    await user.clear(nameField());
    await user.type(nameField(), "tower {Enter}");
    expect(
      screen.getByText("A schematic with this name already exists."),
    ).toBeTruthy();
    expect(nameField().getAttribute("aria-invalid")).toBe("true");
    expect(onSave).not.toHaveBeenCalled();

    await user.type(nameField(), "2");
    expect(button("Save").disabled).toBe(false);
    expect(nameField().getAttribute("aria-invalid")).toBeNull();
  });

  test("overwrites the original without a name, whatever the name field holds", async () => {
    const { user, onSave } = renderDialog({ suggestion: "house" });
    expect(button("Save").disabled).toBe(true);

    await user.click(
      screen.getByRole("radio", { name: /^Overwrite house\.nbt/ }),
    );

    expect(nameField().disabled).toBe(true);
    expect(
      screen.queryByText("A schematic with this name already exists."),
    ).toBeNull();

    await user.click(button("Overwrite"));

    expect(onSave).toHaveBeenCalledWith(null);
  });

  test("holds both buttons while the schematic is being written", () => {
    renderDialog({ busy: true });

    expect(button("Save").disabled).toBe(true);
    expect(button("Cancel").disabled).toBe(true);
  });

  test("starts over on the new suggestion when it opens again", async () => {
    const { user, show } = renderDialog();
    await user.click(
      screen.getByRole("radio", { name: /^Overwrite house\.nbt/ }),
    );
    expect(button("Overwrite")).toBeTruthy();

    show({ open: false });
    show({ open: true, suggestion: "house (modified)" });

    expect(nameField().value).toBe("house (modified)");
    expect(nameField().disabled).toBe(false);
    expect(button("Save")).toBeTruthy();
  });

  test("closes without saving on Cancel", async () => {
    const { user, onClose, onSave } = renderDialog();

    await user.click(button("Cancel"));

    expect(onClose).toHaveBeenCalledTimes(1);
    expect(onSave).not.toHaveBeenCalled();
  });
});
