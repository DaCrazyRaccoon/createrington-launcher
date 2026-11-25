import { act, waitFor } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { showFailure } from "@/components/toasts/show";
import { fails } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useSetAsideNotice } from "./use-set-aside-notice";

vi.mock("@/components/toasts/show", () => ({ showFailure: vi.fn() }));

beforeEach(() => {
  vi.mocked(showFailure).mockReset();
});

test("says that the settings were unreadable and where the old file is kept", async () => {
  renderHookWith(() => useSetAsideNotice(), {
    settings_set_aside_take: "settings.broken.json",
  });

  await waitFor(() =>
    expect(showFailure).toHaveBeenCalledWith(
      "The launcher settings could not be read, so the defaults apply. The old file is kept as settings.broken.json.",
    ),
  );
});

test("says nothing when no settings file was set aside, or that cannot be told", async () => {
  const none = renderHookWith(() => useSetAsideNotice(), {
    settings_set_aside_take: null,
  });
  await waitFor(() =>
    expect(none.backend.argsOf("settings_set_aside_take")).toHaveLength(1),
  );
  await act(async () => undefined);
  none.unmount();

  const unreadable = renderHookWith(() => useSetAsideNotice(), {
    settings_set_aside_take: fails({ kind: "disk", message: "Unreadable" }),
  });
  await waitFor(() =>
    expect(unreadable.backend.argsOf("settings_set_aside_take")).toHaveLength(
      1,
    ),
  );
  await act(async () => undefined);

  expect(showFailure).not.toHaveBeenCalled();
});
