import { screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";
import { JavaSelect } from "@/components/java-select";
import { showFailure } from "@/components/toasts/show";
import type { JavaOption } from "@/lib/javaOptions";
import { fails, type Commands } from "@/test/backend";
import { renderWith } from "@/test/render";

vi.mock("@/components/toasts/show", () => ({ showFailure: vi.fn() }));

const TEMURIN: JavaOption = {
  path: "C:/java/temurin-21/bin/javaw.exe",
  label: "Temurin 21.0.4",
  problem: null,
};
const ZULU: JavaOption = {
  path: "C:/java/zulu-17/bin/javaw.exe",
  label: "Zulu 17 · Skyblock",
  problem: null,
};

const PICKED = "D:/jdk/bin/javaw.exe";
const DIALOG = "plugin:dialog|open";

interface Setup {
  options?: JavaOption[];
  chosen?: string | null;
  launcherLabel?: string;
  disabled?: boolean;
  commands?: Commands;
}

function renderSelect({
  options = [TEMURIN, ZULU],
  chosen = null,
  launcherLabel,
  disabled = false,
  commands = {},
}: Setup = {}) {
  const onChoose = vi.fn();
  const rendered = renderWith(
    <JavaSelect
      label="Java"
      options={options}
      chosen={chosen}
      launcherLabel={launcherLabel}
      disabled={disabled}
      align="end"
      onChoose={onChoose}
    />,
    commands,
  );
  return { ...rendered, onChoose };
}

function trigger(): HTMLElement {
  return screen.getByRole("combobox", { name: "Java" });
}

async function opened(setup: ReturnType<typeof renderSelect>) {
  await setup.user.click(trigger());
  return screen.getByRole("listbox");
}

beforeEach(() => {
  vi.mocked(showFailure).mockReset();
});

describe("JavaSelect", () => {
  test("asks for a Java while none is chosen and the launcher has none to offer", () => {
    renderSelect();

    expect(trigger().textContent).toBe("Choose a Java");
  });

  test("shows the launcher's own Java while none is chosen", () => {
    renderSelect({ launcherLabel: "Java 21 of the launcher" });

    expect(trigger().textContent).toBe("Java 21 of the launcher");
  });

  test("lists the launcher's Java, the known ones and the file picker, and chooses a known one by its path", async () => {
    const setup = renderSelect({ launcherLabel: "Java 21 of the launcher" });

    const list = await opened(setup);
    expect(
      within(list)
        .getAllByRole("option")
        .map((option) => option.textContent),
    ).toEqual([
      "Java 21 of the launcher",
      "Temurin 21.0.4",
      "Zulu 17 · Skyblock",
      "Choose a file",
    ]);
    await setup.user.click(
      within(list).getByRole("option", { name: "Zulu 17 · Skyblock" }),
    );

    expect(setup.onChoose).toHaveBeenCalledExactlyOnceWith(ZULU.path);
  });

  test("goes back to the launcher's Java as no path at all", async () => {
    const setup = renderSelect({
      chosen: TEMURIN.path,
      launcherLabel: "Java 21 of the launcher",
    });
    expect(trigger().textContent).toBe("Temurin 21.0.4");

    const list = await opened(setup);
    await setup.user.click(
      within(list).getByRole("option", { name: "Java 21 of the launcher" }),
    );

    expect(setup.onChoose).toHaveBeenCalledExactlyOnceWith(null);
  });

  test("chooses the file the player picked", async () => {
    const setup = renderSelect({ commands: { [DIALOG]: PICKED } });

    const list = await opened(setup);
    await setup.user.click(
      within(list).getByRole("option", { name: "Choose a file" }),
    );

    await waitFor(() =>
      expect(setup.onChoose).toHaveBeenCalledExactlyOnceWith(PICKED),
    );
  });

  test("chooses nothing when the player closes the file picker", async () => {
    const setup = renderSelect({ commands: { [DIALOG]: null } });

    const list = await opened(setup);
    await setup.user.click(
      within(list).getByRole("option", { name: "Choose a file" }),
    );

    await waitFor(() => expect(setup.backend.argsOf(DIALOG)).toHaveLength(1));
    expect(setup.onChoose).not.toHaveBeenCalled();
    expect(showFailure).not.toHaveBeenCalled();
  });

  test("says so when the file picker could not be opened", async () => {
    const refused = { kind: "io", message: "No dialog." };
    const setup = renderSelect({ commands: { [DIALOG]: fails(refused) } });

    const list = await opened(setup);
    await setup.user.click(
      within(list).getByRole("option", { name: "Choose a file" }),
    );

    await waitFor(() => expect(showFailure).toHaveBeenCalledWith(refused));
    expect(setup.onChoose).not.toHaveBeenCalled();
  });

  test("does not open while it is disabled", async () => {
    const setup = renderSelect({ disabled: true });

    await setup.user.click(trigger());

    expect(screen.queryByRole("listbox")).toBeNull();
  });
});
