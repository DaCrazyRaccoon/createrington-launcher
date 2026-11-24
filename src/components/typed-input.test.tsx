import { screen } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import { TypedInput } from "@/components/typed-input";
import { renderWith } from "@/test/render";

interface Setup {
  on?: boolean;
  disabled?: boolean;
  problem?: boolean;
  onChange?: (text: string) => void;
}

function input({
  on = true,
  disabled = false,
  problem = false,
  onChange = () => undefined,
}: Setup) {
  return (
    <TypedInput
      name="Java arguments"
      example="-XX:+UseZGC"
      value=""
      on={on}
      disabled={disabled}
      problem={problem}
      onChange={onChange}
    />
  );
}

function field(): HTMLInputElement {
  return screen.getByRole<HTMLInputElement>("textbox", {
    name: "Java arguments",
  });
}

describe("TypedInput", () => {
  test("shows its example and takes text while its switch is on", async () => {
    const onChange = vi.fn();
    const { user } = renderWith(input({ onChange }));

    expect(field().placeholder).toBe("-XX:+UseZGC");
    await user.type(field(), "-");

    expect(onChange).toHaveBeenCalledExactlyOnceWith("-");
  });

  test("is closed and shows no example while its switch is off", () => {
    renderWith(input({ on: false }));

    expect(field().disabled).toBe(true);
    expect(field().placeholder).toBe("");
  });

  test("is closed while the form is, even with its switch on", () => {
    renderWith(input({ disabled: true }));

    expect(field().disabled).toBe(true);
    expect(field().placeholder).toBe("-XX:+UseZGC");
  });

  test("is marked invalid only while it has a problem", () => {
    const { rerender } = renderWith(input({ problem: true }));
    expect(field().getAttribute("aria-invalid")).toBe("true");

    rerender(input({ problem: false }));

    expect(field().hasAttribute("aria-invalid")).toBe(false);
  });
});
