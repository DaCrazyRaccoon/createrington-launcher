import { beforeEach, describe, expect, test, vi } from "vitest";
import { invoke } from "@/lib/invoke";
import { openPage } from "@/components/open-page";
import { showFailure } from "@/components/toasts/show";

vi.mock("@/lib/invoke", () => ({ invoke: vi.fn() }));
vi.mock("@/components/toasts/show", () => ({ showFailure: vi.fn() }));

const asked = vi.mocked(invoke);

beforeEach(() => {
  asked.mockReset();
  vi.mocked(showFailure).mockReset();
});

describe("openPage", () => {
  test("asks Rust to open the address and says nothing when it did", async () => {
    asked.mockResolvedValue(undefined);

    openPage("https://example.org/a");
    await Promise.resolve();

    expect(asked).toHaveBeenCalledWith("link_open", {
      url: "https://example.org/a",
    });
    expect(showFailure).not.toHaveBeenCalled();
  });

  test("tells the player when the address could not be opened", async () => {
    const refused = {
      kind: "not-a-web-link",
      message: "This link cannot be opened.",
    };
    asked.mockRejectedValue(refused);

    openPage("file:///etc/hosts");

    await vi.waitFor(() => expect(showFailure).toHaveBeenCalledWith(refused));
  });
});
