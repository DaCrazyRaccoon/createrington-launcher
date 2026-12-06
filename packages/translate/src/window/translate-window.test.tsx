import { act, cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Catalogue, Entry } from "../catalogue";
import { linkedPair, type FromWindow, type Shown } from "../link";
import type { PickedFile } from "../open";
import { messagesOf, type Work } from "../work";
import { TranslateWindow, type Files } from "./translate-window";

const entry = (
  id: string,
  english: string,
  more: Partial<Entry> = {},
): Entry => ({
  id,
  english,
  context: null,
  notes: [],
  files: ["src/pages/settings/components/troubleshooting-rows.tsx"],
  translation: "",
  ...more,
});

const CATALOGUE: Catalogue = new Map(
  [
    entry("reset", "Reset", {
      notes: ["Heading of the section that resets Java or the settings"],
    }),
    entry("diag", "Diagnostic info", {
      translation: "Diagnostické informácie",
    }),
    entry("open", "Open the log folder"),
    entry("play", "Play"),
    entry("download", "Download {version}"),
    entry(
      "hours",
      "{amount, plural, one {# hour played} other {# hours played}}",
    ),
    entry("never", "Never on this screen", { translation: "Nikdy" }),
  ].map((one) => [one.id, one]),
);

const place = (key: string, label: string, closed = false) => ({
  key,
  label,
  closed,
  passing: false,
});
const DIALOG = place("dialog:Settings", "Dialog: Settings");
const BEHIND = place("behind", "Behind the dialog", true);

const SCREEN: Shown[] = [
  { id: "play", kind: "text", place: BEHIND, values: [{}] },
  { id: "reset", kind: "text", place: DIALOG, values: [{}] },
  { id: "diag", kind: "text", place: DIALOG, values: [{}] },
  { id: "open", kind: "spoken", place: DIALOG, values: [{}] },
  { id: "hours", kind: "text", place: DIALOG, values: [{ amount: 12 }] },
  { id: "unknown", kind: "text", place: DIALOG, values: [{}] },
];
const WITH_VALUE: Shown[] = [
  { id: "reset", kind: "text", place: DIALOG, values: [{}] },
  {
    id: "download",
    kind: "text",
    place: DIALOG,
    values: [{ version: "0.5.9" }],
  },
  { id: "open", kind: "spoken", place: DIALOG, values: [{}] },
];
const FILE = `msgid ""
msgstr ""
"Language: sk\\n"

#. js-lingui-explicit-id
msgid "download"
msgstr ""

#. js-lingui-explicit-id
msgid "open"
msgstr ""
`;

const last = <T,>(all: readonly T[]) => all[all.length - 1];

afterEach(cleanup);

function open({
  catalogue = CATALOGUE as Catalogue | null,
  work = {} as Work,
  save = () => Promise.resolve<string | null>("sk.po"),
  pick = () => Promise.resolve<PickedFile | null>(null),
} = {}) {
  const links = linkedPair();
  const sent: FromWindow[] = [];
  links.probe.listen((message) => sent.push(message));
  const files = {
    keep: vi.fn<Files["keep"]>(() => Promise.resolve()),
    open: vi.fn<Files["open"]>(pick),
    save: vi.fn<Files["save"]>(save),
    showSaved: vi.fn(() => Promise.resolve()),
    howToSend: vi.fn(() => Promise.resolve()),
    folder: "src/locales",
  };
  render(
    <TranslateWindow
      link={links.window}
      languages={["cs", "sk"]}
      language="sk"
      loaded={
        catalogue && {
          source: { language: "sk", catalogue, file: FILE },
          work,
        }
      }
      files={files}
      onLanguage={vi.fn()}
    />,
  );
  const show = (texts: Shown[]) =>
    act(() => links.probe.send({ type: "screen", texts }));
  const texts = () =>
    sent.flatMap((message) =>
      message.type === "texts" ? [message.messages] : [],
    );
  const box = () => screen.getByRole<HTMLTextAreaElement>("textbox");
  return { links, sent, show, texts, box, files, user: userEvent.setup() };
}

test("asks the launcher for its screen and tells it the language", () => {
  const { sent } = open();

  expect(sent).toEqual([{ type: "here" }, { type: "language", code: "sk" }]);
  screen.getByText("Waiting for the launcher's window");
  screen.getByText("2 of 7 translated · 29 %");
});

test("lists the texts on screen under what they sit in", () => {
  const { show } = open();
  show(SCREEN);

  const dialog = screen.getByRole("region", { name: "Dialog: Settings" });
  expect(
    within(dialog)
      .getAllByRole("button")
      .map((row) => row.textContent),
  ).toEqual([
    "Dialog: Settings4",
    "ResetNot translated",
    "Diagnostic infoDiagnostické informácie",
    "Open the log folderNot translatedRead aloud",
    "# hours playedNot translatedCounted",
  ]);
  expect(screen.getByText("On screen").textContent).toBe("On screen 5");
});

test("keeps what is behind a dialog closed until it is opened", async () => {
  const { show, user } = open();
  show(SCREEN);
  const behind = screen.getByRole("button", { name: /Behind the dialog/ });

  expect(behind.getAttribute("aria-expanded")).toBe("false");
  expect(screen.queryByRole("button", { name: /^Play/ })).toBeNull();

  await user.click(behind);
  screen.getByRole("button", { name: /^Play/ });
});

test("opens a row with its note and file, and rings it in the launcher", async () => {
  const { show, sent, user } = open();
  show(SCREEN);

  await user.click(screen.getByRole("button", { name: /^Reset/ }));

  const opened = screen.getByRole("group", { name: "Reset" });
  within(opened).getByText(
    "Heading of the section that resets Java or the settings",
  );
  within(opened).getByText(
    "src/pages/settings/components/troubleshooting-rows.tsx",
  );
  expect(sent[sent.length - 1]).toEqual({ type: "select", id: "reset" });
});

test("opens the row of a text picked in the launcher, in a closed group too", () => {
  const { show, links } = open();
  show(SCREEN);

  act(() => links.probe.send({ type: "picked", id: "play" }));

  screen.getByRole("group", { name: "Play" });
});

test("shows a counted text as the launcher draws it when it is open", async () => {
  const { show, user } = open();
  show(SCREEN);

  await user.click(screen.getByRole("button", { name: /hours played/ }));

  const opened = screen.getByRole("group", { name: "# hours played" });
  expect(opened.querySelector("p")?.textContent).toBe(
    "1 hour played12 hours played",
  );
  expect(
    within(opened).queryByRole("button", { name: "Same as English" }),
  ).toBeNull();
});

test("writes a counted text in boxes: kept at once, and in the launcher once it is whole", async () => {
  const { show, texts, files, user } = open();
  show(SCREEN);
  await user.click(screen.getByRole("button", { name: /hours played/ }));

  await user.type(
    screen.getByRole("textbox", { name: "The sentence for 1" }),
    "# hodina",
  );

  const half = {
    by: "amount",
    parts: {},
    sentence: { amount: { one: "# hodina" } },
  };
  expect(last(files.keep.mock.calls)).toEqual(["sk", { hours: half }]);
  expect(last(texts())).toEqual(
    messagesOf([CATALOGUE.get("hours") as Entry], {}),
  );
  screen.getByText("2 of 7 translated · 29 %");

  await user.type(
    screen.getByRole("textbox", { name: "The sentence for 0, 5, 6 …" }),
    "# hodín",
  );

  const whole = {
    ...half,
    sentence: { amount: { one: "# hodina", other: "# hodín" } },
  };
  expect(last(files.keep.mock.calls)).toEqual(["sk", { hours: whole }]);
  expect(last(texts())).toEqual(
    messagesOf([CATALOGUE.get("hours") as Entry], {
      hours: "{amount, plural, one {# hodina} other {# hodín}}",
    }),
  );
  screen.getByText("3 of 7 translated · 43 %");
  screen.getByText("1 changed, kept on this computer");
});

test("lists a counted text by what it makes on the launcher's screen", async () => {
  const { show } = open({
    work: {
      hours: {
        by: "amount",
        parts: {},
        sentence: { amount: { one: "# hodina", other: "# hodín" } },
      },
    },
  });
  show(SCREEN);

  screen.getByRole("button", { name: /# hours played12 hodínCounted$/ });
});

test("opens a counted translation the boxes cannot hold as its braces, and in boxes once it is emptied", async () => {
  const { show, box, user } = open({
    work: { hours: "{amount, plural, offset:1 other {# hodín}}" },
  });
  show(SCREEN);

  await user.click(screen.getByRole("button", { name: /hours played/ }));

  expect(box().value).toBe("{amount, plural, offset:1 other {# hodín}}");
  screen.getByText(/Written with braces the boxes cannot hold/);

  await user.clear(box());

  screen.getByRole("textbox", { name: "The sentence for 1" });
  expect(screen.queryByText(/Written with braces/)).toBeNull();
});

test("goes on to a counted text nobody translated", async () => {
  const { show, user } = open();
  show(SCREEN);
  await user.click(
    screen.getByRole("button", { name: /^Open the log folder/ }),
  );

  await user.click(screen.getByRole("button", { name: /^Next/ }));

  screen.getByRole("group", { name: "# hours played" });
});

test("can leave out what is translated", async () => {
  const { show, user } = open();
  show(SCREEN);

  await user.click(screen.getByRole("switch"));

  expect(screen.queryByRole("button", { name: /^Diagnostic info/ })).toBeNull();
  screen.getByRole("button", { name: /^Reset/ });
});

test("tells the launcher again when it starts in another language", () => {
  const { links, sent } = open();

  act(() => links.probe.send({ type: "ready", language: "en" }));
  expect(sent[sent.length - 1]).toEqual({ type: "language", code: "sk" });

  const before = sent.length;
  act(() => links.probe.send({ type: "ready", language: "sk" }));
  expect(sent).toHaveLength(before);
});

test("shows what is typed in the launcher at once and keeps it", async () => {
  const { show, texts, box, files, user } = open();
  show(WITH_VALUE);
  await user.click(screen.getByRole("button", { name: /^Reset/ }));

  await user.type(box(), "Zahodiť");

  expect(texts()).toHaveLength("Zahodiť".length);
  expect(texts()[0]).toEqual({ reset: ["Z"] });
  expect(last(texts())).toEqual({ reset: ["Zahodiť"] });
  screen.getByText("3 of 7 translated · 43 %");
  screen.getByText("1 changed, kept on this computer");
  await vi.waitFor(() =>
    expect(files.keep).toHaveBeenLastCalledWith("sk", { reset: "Zahodiť" }),
  );
});

test("starts from the kept work and shows it to a launcher that starts", () => {
  const { show, links, texts } = open({ work: { reset: "Zahodiť" } });
  show(WITH_VALUE);

  expect(texts()).toEqual([{ reset: ["Zahodiť"] }]);
  screen.getByRole("button", { name: /^Changed here\s*Reset/ });
  screen.getByText("3 of 7 translated · 43 %");

  act(() => links.probe.send({ type: "ready", language: "sk" }));
  expect(texts()).toHaveLength(2);
});

test("goes back to the English in the launcher when the box is emptied", async () => {
  const { show, texts, box, user } = open({ work: { reset: "Z" } });
  show(WITH_VALUE);
  await user.click(screen.getByRole("button", { name: /Reset/ }));

  await user.clear(box());

  expect(last(texts())).toEqual({ reset: ["Reset"] });
  expect(screen.queryByText(/kept on this computer/)).toBeNull();
});

test("puts a value in with a click and says what the text makes", async () => {
  const { show, box, user } = open();
  show(WITH_VALUE);
  await user.click(screen.getByRole("button", { name: /^Download/ }));
  const opened = screen.getByRole("group", { name: "Download {version}" });

  await user.type(box(), "Stiahnuť ");
  within(opened).getByRole("status");
  expect(opened.textContent).toContain(
    "{version} is missing. The launcher puts a value there, so the translation needs it too.",
  );
  screen.getByText("2 of 7 translated · 29 %");

  await user.click(within(opened).getByRole("button", { name: "{version}" }));

  expect(box().value).toBe("Stiahnuť {version}");
  expect(document.activeElement).toBe(box());
  expect(within(opened).queryByRole("status")).toBeNull();
  expect(opened.textContent).toContain("Makes Stiahnuť 0.5.9");
  screen.getByText("3 of 7 translated · 43 %");
});

test("shows a text with a problem in the launcher as far as it can be drawn", async () => {
  const { show, texts, box, user } = open();
  show(WITH_VALUE);
  await user.click(screen.getByRole("button", { name: /^Download/ }));

  await user.type(box(), "Stiahnuť {{version");

  expect(box().value).toBe("Stiahnuť {version");
  expect(last(texts())).toEqual({ download: ["Download ", ["version"]] });
  expect(texts()["Stiahnuť".length]).toEqual({ download: ["Stiahnuť "] });
});

test("Enter goes to the next text nobody translated, past the others", async () => {
  const { show, box, sent, user } = open();
  show(SCREEN);
  await user.click(screen.getByRole("button", { name: /^Reset/ }));

  await user.type(box(), "Zahodiť{Enter}");

  screen.getByRole("group", { name: "Open the log folder" });
  expect(last(sent)).toEqual({ type: "select", id: "open" });
  expect(document.activeElement).toBe(box());
  expect(box().value).toBe("");

  await user.type(box(), "x{Enter}");
  screen.getByRole("group", { name: "# hours played" });
});

test("Next opens the following row when everything is translated", async () => {
  const { show, user } = open({
    work: {
      reset: "a",
      open: "b",
      play: "c",
      download: "{version}",
      hours: "{amount, plural, other {#}}",
    },
  });
  show(SCREEN);
  await user.click(screen.getByRole("button", { name: /Diagnostic info/ }));

  await user.click(screen.getByRole("button", { name: /^Next/ }));

  screen.getByRole("group", { name: "Open the log folder" });
});

test("takes the English as the translation", async () => {
  const { show, texts, box, user } = open();
  show(WITH_VALUE);
  await user.click(screen.getByRole("button", { name: /^Download/ }));

  await user.click(screen.getByRole("button", { name: "Same as English" }));

  expect(box().value).toBe("Download {version}");
  expect(last(texts())).toEqual({ download: ["Download ", ["version"]] });
  screen.getByText("3 of 7 translated · 43 %");
});

test("leaves out a text with a problem too when only the untranslated are asked for", async () => {
  const { show, user } = open({
    work: { reset: "Zahodiť", download: "Stiahnuť" },
  });
  show(WITH_VALUE);

  await user.click(screen.getByRole("switch"));

  expect(screen.queryByRole("button", { name: /Reset/ })).toBeNull();
  screen.getByRole("button", { name: /^Has a problem\s*Download/ });
});

test("saves the file with what was typed and says what to do with it", async () => {
  const { show, files, user } = open({
    work: { download: "Stiahnuť {version}", reset: "Zahodiť", open: "{x}" },
    save: () => Promise.resolve("sk (2).po"),
  });
  show(WITH_VALUE);

  await user.click(screen.getByRole("button", { name: "Save as…" }));

  const dialog = await screen.findByRole("dialog", { name: "sk (2).po saved" });
  expect(files.save).toHaveBeenCalledOnce();
  const [language, text] = files.save.mock.calls[0];
  expect(language).toBe("sk");
  expect(text).toContain('msgid "download"\nmsgstr "Stiahnuť {version}"');
  within(dialog).getByText(
    "1 of 7 texts are translated, 1 of them new since the build.",
  );
  within(dialog).getByText(
    "1 text with a problem is not in it. It stays kept here until it is right.",
  );
  within(dialog).getByText(
    "The file holds the texts of this build. Newer texts are added when it is taken in, and can be translated in a later build.",
  );
  expect(dialog.textContent).toContain("replaces src/locales/sk.po");

  await user.click(
    within(dialog).getByRole("button", { name: "Show in folder" }),
  );
  expect(files.showSaved).toHaveBeenCalledOnce();
  await user.click(
    within(dialog).getByRole("button", { name: "How to send it" }),
  );
  expect(files.howToSend).toHaveBeenCalledOnce();
  await user.click(within(dialog).getByRole("button", { name: "Done" }));
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("says nothing when the translator saves nowhere, and why when the file is refused", async () => {
  const refused = { message: "Could not save the file." };
  const answers = [() => Promise.resolve(null), () => Promise.reject(refused)];
  const { files, user } = open({
    save: () => answers.shift()?.() ?? Promise.resolve(null),
  });

  await user.click(screen.getByRole("button", { name: "Save as…" }));
  await vi.waitFor(() => expect(files.save).toHaveBeenCalledOnce());
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(screen.queryByRole("alert")).toBeNull();

  await user.click(screen.getByRole("button", { name: "Save as…" }));
  expect((await screen.findByRole("alert")).textContent).toBe(
    "Could not save the file.",
  );
});

test("says why the work could not be kept", async () => {
  const { show, box, files, user } = open();
  files.keep.mockRejectedValue({
    message: "Could not keep the translations on this computer.",
  });
  show(WITH_VALUE);
  await user.click(screen.getByRole("button", { name: /^Reset/ }));

  await user.type(box(), "Z");

  expect((await screen.findByRole("alert")).textContent).toBe(
    "Could not keep the translations on this computer.",
  );
});

test("keeps every change at once, one write at a time, and ends with the latest", async () => {
  const { show, box, files, user } = open();
  const written: (() => void)[] = [];
  files.keep.mockImplementation(
    () => new Promise((done) => written.push(done)),
  );
  show(WITH_VALUE);
  await user.click(screen.getByRole("button", { name: /^Reset/ }));

  await user.type(box(), "Zah");
  expect(files.keep.mock.calls).toEqual([["sk", { reset: "Z" }]]);

  await act(async () => written[0]());
  expect(files.keep.mock.calls[1]).toEqual(["sk", { reset: "Zah" }]);

  await act(async () => written[1]());
  expect(files.keep).toHaveBeenCalledTimes(2);
});

Element.prototype.scrollIntoView ??= () => undefined;
Element.prototype.hasPointerCapture ??= () => false;

const ROW_HEIGHT = 56;
const ROWS_IN_VIEW = 10;

// The list of every text draws the rows that fit its height, and jsdom lays
// nothing out.
beforeEach(() => {
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(
    ROWS_IN_VIEW * ROW_HEIGHT,
  );
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(
    ROW_HEIGHT,
  );
});
afterEach(() => vi.restoreAllMocks());

const translation = () =>
  screen.getByRole<HTMLTextAreaElement>("textbox", {
    name: "Slovak translation",
  });
const allTexts = () => screen.getByRole("tabpanel", { name: /All texts/ });
const rowsOf = (panel: HTMLElement) =>
  within(panel)
    .queryAllByRole("button")
    .filter((row) => !row.hasAttribute("aria-label"))
    .map((row) => row.textContent);

async function openAllTexts(opened: ReturnType<typeof open>) {
  await opened.user.click(screen.getByRole("tab", { name: /All texts/ }));
  return opened;
}

test("lists every text of the file under All texts, on the launcher's screen or not", async () => {
  const { show } = await openAllTexts(open());
  show(SCREEN);

  expect(screen.getByRole("tab", { name: /All texts/ }).textContent).toBe(
    "All texts 7",
  );
  expect(rowsOf(allTexts())).toEqual([
    "ResetNot translated",
    "Diagnostic infoDiagnostické informácie",
    "Open the log folderNot translatedRead aloud",
    "PlayNot translated",
    "Download {version}Not translated",
    "# hours playedNot translatedCounted",
    "Never on this screenNikdy",
  ]);
  expect(screen.queryByRole("switch")).toBeNull();
});

test("lists every text before the launcher's window has answered", async () => {
  await openAllTexts(open());

  expect(rowsOf(allTexts())).toHaveLength(7);
});

test("says in the editor of a text that the launcher does not show it", async () => {
  const { show, user } = await openAllTexts(open());
  show(SCREEN);

  await user.click(screen.getByRole("button", { name: /^Never on this/ }));
  within(screen.getByRole("group", { name: "Never on this screen" })).getByText(
    "Not on the launcher's screen right now",
  );

  await user.click(screen.getByRole("button", { name: /^Reset/ }));
  expect(
    within(screen.getByRole("group", { name: "Reset" })).queryByText(
      "Not on the launcher's screen right now",
    ),
  ).toBeNull();
});

test("keeps what is typed for a text the launcher does not show, and tells the launcher", async () => {
  const { show, texts, files, user } = await openAllTexts(open());
  show(SCREEN);
  await user.click(screen.getByRole("button", { name: /^Download/ }));

  await user.type(translation(), "Stiahnuť {{version}");

  expect(last(texts())).toEqual({ download: ["Stiahnuť ", ["version"]] });
  await vi.waitFor(() =>
    expect(files.keep).toHaveBeenLastCalledWith("sk", {
      download: "Stiahnuť {version}",
    }),
  );
});

test("searches the English and the translations", async () => {
  const { user } = await openAllTexts(open());
  const search = screen.getByRole("textbox", { name: "Search the texts" });

  await user.type(search, "LOG");
  expect(rowsOf(allTexts())).toEqual(["Open the log folderNot translated"]);

  await user.clear(search);
  await user.type(search, "nikdy");
  expect(
    within(allTexts()).getByRole("button", { name: /^Never on this/ }),
  ).toBeTruthy();

  await user.clear(search);
  await user.type(search, "no such text");
  within(allTexts()).getByText("No text matches");

  await user.click(screen.getByRole("button", { name: "Clear the search" }));
  expect(search).toHaveProperty("value", "");
  expect(document.activeElement).toBe(search);
  expect(rowsOf(allTexts())).toHaveLength(7);
});

test("narrows the texts with the filter", async () => {
  const { user } = await openAllTexts(
    open({ work: { reset: "Zahodiť", download: "Stiahnuť" } }),
  );
  const names = () =>
    rowsOf(allTexts()).map((row) => row?.replace(/Not translated.*$/, ""));
  const pick = async (filter: string) => {
    await user.click(screen.getByRole("combobox", { name: "Filter" }));
    await user.click(screen.getByRole("option", { name: filter }));
  };

  await pick("Counted texts");
  expect(names()).toEqual(["# hours played"]);

  await pick("Untranslated");
  expect(names()).toEqual([
    "Open the log folder",
    "Play",
    "Has a problemDownload {version}Stiahnuť",
    "# hours played",
  ]);

  await pick("Changed here");
  expect(names()).toEqual([
    "Changed hereResetZahodiť",
    "Has a problemDownload {version}Stiahnuť",
  ]);

  await pick("With a problem");
  expect(names()).toEqual(["Has a problemDownload {version}Stiahnuť"]);
});

test("closes the open text when another is searched for, and lets go of it in the launcher", async () => {
  const { sent, user } = await openAllTexts(open());
  await user.click(screen.getByRole("button", { name: /^Reset/ }));

  await user.type(
    screen.getByRole("textbox", { name: "Search the texts" }),
    "play",
  );

  expect(screen.queryByRole("group", { name: "Reset" })).toBeNull();
  expect(rowsOf(allTexts())).toEqual([
    "PlayNot translated",
    "# hours playedNot translatedCounted",
  ]);
  expect(last(sent)).toEqual({ type: "select", id: null });
});

test("keeps the open text in the list when what is typed in it no longer fits the search", async () => {
  const { user } = await openAllTexts(open());
  await user.type(
    screen.getByRole("textbox", { name: "Search the texts" }),
    "diagnostické",
  );
  await user.click(screen.getByRole("button", { name: /^Diagnostic info/ }));

  await user.clear(translation());

  screen.getByRole("group", { name: "Diagnostic info" });
});

test("Enter goes down the file to the next text nobody translated", async () => {
  const { user } = await openAllTexts(open());
  await user.click(screen.getByRole("button", { name: /^Reset/ }));

  await user.type(translation(), "{Enter}");
  screen.getByRole("group", { name: "Open the log folder" });

  await user.type(translation(), "{Enter}");
  screen.getByRole("group", { name: "Play" });
});

test("opens the row of a text picked in the launcher under All texts too, whatever is searched for", async () => {
  const { show, links, user } = await openAllTexts(open());
  show(SCREEN);
  await user.type(
    screen.getByRole("textbox", { name: "Search the texts" }),
    "log",
  );

  act(() => links.probe.send({ type: "picked", id: "play" }));

  within(allTexts()).getByRole("group", { name: "Play" });
  within(allTexts()).getByRole("button", { name: /^Open the log folder/ });
});

test("draws only the rows the list is scrolled to, and the open one", async () => {
  const catalogue: Catalogue = new Map(
    Array.from({ length: 300 }, (_, at) => [
      `text-${at}`,
      entry(`text-${at}`, `Text ${at}`),
    ]),
  );
  const { user } = await openAllTexts(open({ catalogue }));
  const drawn = () =>
    within(allTexts())
      .getAllByRole("button", { name: /^Text \d+/ })
      .map((row) => row.textContent?.replace("Not translated", ""));

  expect(drawn()[0]).toBe("Text 0");
  expect(drawn().length).toBeLessThan(30);

  await user.click(screen.getByRole("button", { name: /^Text 2Not/ }));
  const list = within(allTexts()).getByRole("region", { name: "Texts" });
  list.scrollTop = ROW_HEIGHT * 200;
  act(() => {
    list.dispatchEvent(new Event("scroll"));
  });

  expect(drawn()).toContain("Text 200");
  expect(drawn()).not.toContain("Text 0");
  expect(drawn().length).toBeLessThan(30);
  screen.getByRole("group", { name: "Text 2" });
});

test("takes an apostrophe as a letter: written twice before a value, shown once, and the value stays", async () => {
  const { show, texts, files, user } = open();
  show(WITH_VALUE);
  await user.click(screen.getByRole("button", { name: /^Download/ }));

  await user.type(translation(), "'{{version}' isn't");

  expect(translation().value).toBe("'{version}' isn't");
  expect(last(texts())).toEqual({
    download: ["'", ["version"], "' isn't"],
  });
  expect(screen.queryByRole("status")).toBeNull();
  screen.getByText("'0.5.9' isn't");
  await vi.waitFor(() =>
    expect(files.keep).toHaveBeenLastCalledWith("sk", {
      download: "''{version}' isn't",
    }),
  );
});

test("puts a value in after an apostrophe at the caret", async () => {
  const { show, files, user } = open();
  show(WITH_VALUE);
  await user.click(screen.getByRole("button", { name: /^Download/ }));

  await user.type(translation(), "a' isn't");
  translation().setSelectionRange(2, 2);
  await user.click(screen.getByRole("button", { name: "{version}" }));

  expect(translation().value).toBe("a'{version} isn't");
  expect(translation().selectionStart).toBe("a'{version}".length);
  await vi.waitFor(() =>
    expect(files.keep).toHaveBeenLastCalledWith("sk", {
      download: "a''{version} isn't",
    }),
  );
});

test("shows a kept text with an apostrophe written twice once, in the list and in its box", async () => {
  const { show, user } = open({ work: { download: "''{version}' isn't" } });
  show(WITH_VALUE);

  const row = screen.getByRole("button", { name: /Download {version}/ });
  expect(row.textContent).toContain("'{version}' isn't");
  expect(row.textContent).not.toContain("''");

  await user.click(row);
  expect(translation().value).toBe("'{version}' isn't");
});

test("lets go of a counted text whose boxes were typed in and emptied again", async () => {
  const { show, files, user } = open();
  show(SCREEN);
  await user.click(screen.getByRole("button", { name: /hours played/ }));
  const one = screen.getByRole("textbox", { name: "The sentence for 1" });

  await user.type(one, "x");
  await user.clear(one);

  await vi.waitFor(() => expect(files.keep).toHaveBeenLastCalledWith("sk", {}));
  expect(screen.queryByText(/changed, kept on this computer/)).toBeNull();
});

const picked = (language: string, texts: Record<string, string>) => ({
  name: `${language}.po`,
  text: [
    `msgid ""\nmsgstr ""\n"Language: ${language}\\n"\n`,
    ...Object.entries(texts).map(
      ([id, text]) =>
        `#. js-lingui-explicit-id\nmsgid "${id}"\nmsgstr "${text}"\n`,
    ),
  ].join("\n"),
});

test("says what a file holds before it is opened, then takes it in and shows it in the launcher", async () => {
  const { show, texts, files, user } = open({
    work: { reset: "Aaa" },
    pick: () =>
      Promise.resolve(
        picked("sk", {
          reset: "Bbb",
          diag: "Diagnostické informácie",
          open: "Ccc",
          download: "Stiahnuť",
          gone: "Ddd",
        }),
      ),
  });
  show(WITH_VALUE);

  await user.click(screen.getByRole("button", { name: "Open…" }));

  const dialog = await screen.findByRole("dialog", { name: "Open sk.po?" });
  within(dialog).getByText("sk.po holds 5 translations.");
  expect(
    within(dialog)
      .getAllByRole("listitem")
      .map((line) => line.textContent),
  ).toEqual([
    "2 are new here.",
    "1 replaces what you typed here.",
    "1 belongs to a text this build does not have and is left out.",
    "1 has a problem and comes in marked red.",
  ]);
  expect(files.keep).not.toHaveBeenCalled();

  await user.click(within(dialog).getByRole("button", { name: "Open" }));

  expect(screen.queryByRole("dialog")).toBeNull();
  expect(last(files.keep.mock.calls)).toEqual([
    "sk",
    { reset: "Bbb", open: "Ccc", download: "Stiahnuť" },
  ]);
  expect(Object.keys(last(texts()) ?? {})).toEqual([
    "reset",
    "open",
    "download",
  ]);
  screen.getByRole("button", { name: /Reset.*Bbb/ });
  screen.getByText("3 changed, kept on this computer");
});

test("takes nothing of a file the translator does not open after all", async () => {
  const { files, user } = open({
    pick: () => Promise.resolve(picked("sk", { reset: "Bbb" })),
  });

  await user.click(screen.getByRole("button", { name: "Open…" }));
  const dialog = await screen.findByRole("dialog", { name: "Open sk.po?" });
  within(dialog).getByText("sk.po holds 1 translation.");
  within(dialog).getByText("1 is new here.");
  await user.click(within(dialog).getByRole("button", { name: "Cancel" }));

  expect(screen.queryByRole("dialog")).toBeNull();
  expect(files.keep).not.toHaveBeenCalled();
});

test("does not open a file of another language, and says which language to switch to", async () => {
  const { files, user } = open({
    pick: () => Promise.resolve(picked("cs", { reset: "Bbb" })),
  });

  await user.click(screen.getByRole("button", { name: "Open…" }));

  const dialog = await screen.findByRole("dialog", {
    name: "cs.po was not opened",
  });
  within(dialog).getByText("This file is Czech. Switch to Czech to open it.");
  expect(within(dialog).queryByRole("button", { name: "Open" })).toBeNull();
  await user.click(within(dialog).getByRole("button", { name: "OK" }));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(files.keep).not.toHaveBeenCalled();
});

test("offers nothing to open when a file says no more than is here", async () => {
  const { user } = open({
    pick: () =>
      Promise.resolve(picked("sk", { diag: "Diagnostické informácie" })),
  });

  await user.click(screen.getByRole("button", { name: "Open…" }));

  const dialog = await screen.findByRole("dialog", {
    name: "sk.po has nothing new",
  });
  within(dialog).getByText("Nothing in it differs from what is here.");
  expect(within(dialog).queryByRole("button", { name: "Open" })).toBeNull();
  within(dialog).getByRole("button", { name: "OK" });
});

test("says nothing when no file is picked, and why when one cannot be read", async () => {
  const answers = [
    () => Promise.resolve(null),
    () => Promise.reject({ message: "Could not read the file." }),
  ];
  const { files, user } = open({
    pick: () => answers.shift()?.() ?? Promise.resolve(null),
  });

  await user.click(screen.getByRole("button", { name: "Open…" }));
  await vi.waitFor(() => expect(files.open).toHaveBeenCalledOnce());
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(screen.queryByRole("alert")).toBeNull();

  await user.click(screen.getByRole("button", { name: "Open…" }));
  expect((await screen.findByRole("alert")).textContent).toBe(
    "Could not read the file.",
  );
});

const ALIKE: Catalogue = new Map(
  [
    entry("all-servers", "All", { context: "Servers tab" }),
    entry("all-kinds", "All", { context: "Content kinds tab" }),
    entry("play", "Play"),
  ].map((one) => [one.id, one]),
);
const PAGE = place("page", "Page");

test("tells texts that read the same in English apart by what the source names them", async () => {
  const { show, user } = open({ catalogue: ALIKE });
  show([
    { id: "all-servers", kind: "text", place: PAGE, values: [{}] },
    { id: "all-kinds", kind: "text", place: PAGE, values: [{}] },
    { id: "play", kind: "text", place: PAGE, values: [{}] },
  ]);

  const rows = within(screen.getByRole("region", { name: "Page" }))
    .getAllByRole("button")
    .slice(1)
    .map((row) => row.textContent);
  expect(rows).toEqual([
    "AllNot translatedServers tab",
    "AllNot translatedContent kinds tab",
    "PlayNot translated",
  ]);

  await user.click(screen.getByRole("button", { name: /Servers tab$/ }));

  within(screen.getByRole("group", { name: "All" })).getByText(
    "Reads the same in English as 1 other text: Content kinds tab. The launcher cannot tell which one it shows, so all are listed until their translations differ.",
  );
});

test("says under All texts too that a text reads the same as another, without a word on the screen", async () => {
  const { user } = open({ catalogue: ALIKE });
  await user.click(screen.getByRole("tab", { name: /^All texts/ }));

  await user.click(screen.getByRole("button", { name: /Servers tab$/ }));

  within(screen.getByRole("group", { name: "All" })).getByText(
    "Reads the same in English as 1 other text: Content kinds tab.",
  );
});
