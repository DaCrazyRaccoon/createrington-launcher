import { screen } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import { PagingFooter } from "@/components/paging-footer";
import { renderWith } from "@/test/render";

interface Setup {
  page: number;
  pages: number | null;
  disabled?: boolean;
}

function renderFooter({ page, pages, disabled = false }: Setup) {
  const onGoTo = vi.fn();
  const rendered = renderWith(
    <PagingFooter
      note="Page 2 of 5"
      page={page}
      pages={pages}
      disabled={disabled}
      onGoTo={onGoTo}
    />,
  );
  return { ...rendered, onGoTo };
}

function button(name: string): HTMLButtonElement {
  return screen.getByRole<HTMLButtonElement>("button", { name });
}

describe("PagingFooter", () => {
  test("goes one page back and one page on from a page in the middle", async () => {
    const { user, onGoTo } = renderFooter({ page: 1, pages: 5 });

    expect(screen.getByText("Page 2 of 5")).toBeTruthy();
    await user.click(button("Previous"));
    await user.click(button("Next"));

    expect(onGoTo.mock.calls).toEqual([[0], [2]]);
  });

  test("has nowhere to go back to on the first page", () => {
    renderFooter({ page: 0, pages: 5 });

    expect(button("Previous").disabled).toBe(true);
    expect(button("Next").disabled).toBe(false);
  });

  test("has nowhere to go on to on the last page", () => {
    renderFooter({ page: 4, pages: 5 });

    expect(button("Previous").disabled).toBe(false);
    expect(button("Next").disabled).toBe(true);
  });

  test("does not go on while the number of pages is unknown", () => {
    renderFooter({ page: 2, pages: null });

    expect(button("Next").disabled).toBe(true);
    expect(button("Previous").disabled).toBe(false);
  });

  test("holds both ways while it is disabled", () => {
    renderFooter({ page: 1, pages: 5, disabled: true });

    expect(button("Previous").disabled).toBe(true);
    expect(button("Next").disabled).toBe(true);
  });
});
