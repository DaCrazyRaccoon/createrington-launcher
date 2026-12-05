import { linkOfWindow } from "@createrington/translate/window";
import { afterEach, expect, test, vi } from "vitest";
import { askedInvoke } from "@/test/asked";
import {
  enterTranslateMode,
  onTranslatingChange,
  startTranslateMode,
  translatingLabelNow,
} from "./translate-mode";
import { reloadWindow, reloadWindowWith } from "./window";

vi.mock("./invoke", () => ({ invoke: vi.fn() }));
vi.mock("./window", () => ({
  reloadWindow: vi.fn(),
  reloadWindowWith: vi.fn(),
}));

const { asked, commands } = askedInvoke();
const redraw = vi.fn();

function at(search: string) {
  window.history.replaceState(null, "", `${window.location.pathname}${search}`);
}

afterEach(() => {
  at("");
  localStorage.clear();
  delete document.documentElement.dataset.language;
  vi.mocked(reloadWindow).mockClear();
  vi.mocked(reloadWindowWith).mockClear();
});

test("stays out of the way until it is asked for", () => {
  expect(startTranslateMode(redraw)).toBeNull();
  expect(translatingLabelNow()).toBeNull();
});

test("opens the window, then starts again in the language to translate", async () => {
  document.documentElement.dataset.language = "sk";

  const entering = enterTranslateMode();
  expect(commands()).toEqual(["translate_open"]);
  expect(reloadWindow).not.toHaveBeenCalled();
  asked[0].answer();
  await entering;

  expect(window.location.search).toBe("?translate=1");
  expect(reloadWindow).toHaveBeenCalledOnce();
});

test("changes the language when the launcher shows one nobody translates", async () => {
  const entering = enterTranslateMode();
  asked[0].answer();
  await entering;

  expect(window.location.search).toBe("?translate=1");
  expect(reloadWindowWith).toHaveBeenCalledWith("language", "cs");
});

async function translateThenClose() {
  at("?translate=1&language=sk");
  await startTranslateMode(redraw);
  const toolWindow = linkOfWindow();
  toolWindow.send({ type: "bye" });
  await vi.waitFor(() => expect(translatingLabelNow()).toBeNull());
  toolWindow.close();
  await vi.waitFor(() => expect(commands()).toEqual(["launcher_settings_get"]));
}

test("says what is translated while the window is open, and ends with it", async () => {
  at("?translate=1&language=sk");
  const told = vi.fn();
  const stop = onTranslatingChange(told);

  await startTranslateMode(redraw);
  expect(translatingLabelNow()).toBe("Translating into Slovak");
  expect(told).toHaveBeenCalledOnce();

  const toolWindow = linkOfWindow();
  toolWindow.send({ type: "bye" });
  await vi.waitFor(() => expect(translatingLabelNow()).toBeNull());
  toolWindow.close();
  stop();

  expect(told).toHaveBeenCalledTimes(2);
  expect(window.location.search).toBe("?language=sk");
});

test("goes back to the language of the settings, as they are now", async () => {
  await translateThenClose();
  expect(reloadWindowWith).not.toHaveBeenCalled();

  asked[0].answer({ language: "de" });

  await vi.waitFor(() =>
    expect(reloadWindowWith).toHaveBeenCalledWith("language", "de"),
  );
  expect(reloadWindowWith).toHaveBeenCalledOnce();
});

test("goes back to the language the window started in when the settings cannot be read", async () => {
  await translateThenClose();

  asked[0].refuse(new Error("no settings"));

  await vi.waitFor(() =>
    expect(reloadWindowWith).toHaveBeenCalledWith("language", "en"),
  );
});
