import { screen } from "@testing-library/react";
import { Switch } from "@createrington/ui";
import { expect, test, vi } from "vitest";
import { Blocked } from "@/components/ui/blocked";
import { renderWith } from "@/test/render";

const REASON = "Wait for the downloads to finish";

test("a control without a reason acts and is not marked", async () => {
  const onClick = vi.fn();
  const { user } = renderWith(
    <Blocked reason={null}>
      <button type="button" onClick={onClick}>
        Switch
      </button>
    </Blocked>,
  );
  const button = screen.getByRole("button", { name: "Switch" });

  await user.click(button);

  expect(onClick).toHaveBeenCalledOnce();
  expect(button.hasAttribute("aria-disabled")).toBe(false);
});

test("a blocked control stays focusable, does nothing and says why", async () => {
  const onClick = vi.fn();
  const { user } = renderWith(
    <Blocked reason={REASON}>
      <button type="button" onClick={onClick}>
        Switch
      </button>
    </Blocked>,
  );
  const button = screen.getByRole("button", { name: "Switch" });

  await user.click(button);
  await user.keyboard("{Enter}");

  expect(onClick).not.toHaveBeenCalled();
  expect(button.getAttribute("aria-disabled")).toBe("true");
  expect(document.activeElement).toBe(button);

  await user.hover(button);
  expect((await screen.findByRole("tooltip")).textContent).toBe(REASON);
});

test("a blocked switch keeps its state and the reason hangs on its wrapper", async () => {
  const onChange = vi.fn();
  const { user } = renderWith(
    <Blocked reason={REASON} wrapped>
      <Switch checked aria-label="Show Modrinth" onCheckedChange={onChange} />
    </Blocked>,
  );
  const control = screen.getByRole("switch", { name: "Show Modrinth" });

  await user.click(control);

  expect(onChange).not.toHaveBeenCalled();
  expect(control.getAttribute("aria-checked")).toBe("true");
  expect(control.getAttribute("data-state")).toBe("checked");
  expect(control.getAttribute("aria-disabled")).toBe("true");
});

test("a control that marks itself busy keeps its own mark", () => {
  renderWith(
    <Blocked reason={null}>
      <button type="button" aria-disabled>
        Add an account
      </button>
    </Blocked>,
  );

  expect(
    screen
      .getByRole("button", { name: "Add an account" })
      .getAttribute("aria-disabled"),
  ).toBe("true");
});
