import { beforeEach, describe, expect, test, vi } from "vitest";
import { invoke } from "./invoke";
import { openPage } from "./links";
import { showFailure } from "./toasts";

vi.mock("./invoke", () => ({ invoke: vi.fn() }));
vi.mock("./toasts", () => ({ showFailure: vi.fn() }));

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
