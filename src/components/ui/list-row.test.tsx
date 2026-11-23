import { screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { ListRow } from "@/components/ui/list-row";
import { renderWith } from "@/test/render";

function rowWith(onOpen: () => void) {
  return renderWith(
    <ListRow label="Open the detail of Sodium" onOpen={onOpen}>
      <span>Sodium</span>
      <input aria-label="Note" />
      <button type="button">Install</button>
      <span role="checkbox" aria-checked="false" aria-label="Pick" />
    </ListRow>,
  );
}

test("a click on the row itself opens it", async () => {
  const onOpen = vi.fn();
  const { user } = rowWith(onOpen);

  await user.click(screen.getByText("Sodium"));

  expect(onOpen).toHaveBeenCalledOnce();
});

test("a click on a control inside the row leaves the row closed", async () => {
  const onOpen = vi.fn();
  const { user } = rowWith(onOpen);

  await user.click(screen.getByRole("textbox", { name: "Note" }));
  await user.click(screen.getByRole("button", { name: "Install" }));
  await user.click(screen.getByRole("checkbox", { name: "Pick" }));

  expect(onOpen).not.toHaveBeenCalled();
});

test("Enter and Space open the focused row, a key typed inside it does not", async () => {
  const onOpen = vi.fn();
  const { user } = rowWith(onOpen);

  screen.getByRole("button", { name: "Open the detail of Sodium" }).focus();
  await user.keyboard("{Enter}");
  await user.keyboard(" ");
  expect(onOpen).toHaveBeenCalledTimes(2);

  await user.type(screen.getByRole("textbox", { name: "Note" }), "a b{Enter}");
  expect(onOpen).toHaveBeenCalledTimes(2);
});

test("a row without onOpen is not a button", () => {
  renderWith(
    <ListRow>
      <span>Sodium</span>
    </ListRow>,
  );

  expect(screen.queryByRole("button")).toBeNull();
});
