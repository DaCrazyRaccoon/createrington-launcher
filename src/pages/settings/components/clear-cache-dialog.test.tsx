import { screen, within } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { CacheUsage } from "@/lib/troubleshooting";
import { renderWith } from "@/test/render";
import { ClearCacheDialog } from "./clear-cache-dialog";

const USAGE: CacheUsage = {
  projects: 2_400_000,
  webview: 31_000_000,
  leftovers: 5_200_000,
  previews: 640_000,
  total: 39_240_000,
  webviewClearing: false,
};

function renderDialog(usage: CacheUsage | null) {
  const onClear = vi.fn();
  const onClose = vi.fn();
  const rendered = renderWith(
    <ClearCacheDialog open usage={usage} onClose={onClose} onClear={onClear} />,
  );
  return { ...rendered, onClear, onClose };
}

function sizeOf(part: string): string | null {
  const line = screen.getByText(part).closest("li");
  if (!line) throw new Error(`no line for ${part}`);
  return within(line).getByText(/ (KB|MB|GB)$/).textContent;
}

describe("ClearCacheDialog", () => {
  test("lists what the cache holds with the size of each part", () => {
    renderDialog(USAGE);

    const asked = screen.getByRole("alertdialog", { name: "Clear cache?" });
    expect(within(asked).getAllByRole("listitem")).toHaveLength(4);
    expect(sizeOf("Project data")).toBe("2.4 MB");
    expect(sizeOf("Web cache")).toBe("31 MB");
    expect(sizeOf("Leftover downloads")).toBe("5.2 MB");
    expect(sizeOf("Thumbnails")).toBe("640 KB");
  });

  test("says that the web cache is cleared at the next start, also before the sizes are known", () => {
    renderDialog(null);

    expect(
      screen.getByText(
        "The web cache is in use, so it is cleared at the next launcher start.",
      ),
    ).toBeTruthy();
    expect(screen.queryByRole("list")).toBeNull();
  });

  test("clears on Clear and only closes on Cancel", async () => {
    const cleared = renderDialog(USAGE);
    await cleared.user.click(screen.getByRole("button", { name: "Clear" }));
    expect(cleared.onClear).toHaveBeenCalledTimes(1);
    cleared.unmount();

    const kept = renderDialog(USAGE);
    await kept.user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(kept.onClear).not.toHaveBeenCalled();
    expect(kept.onClose).toHaveBeenCalledTimes(1);
  });
});
