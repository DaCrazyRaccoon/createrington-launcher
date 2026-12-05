import { act, cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import type { Catalogue, Entry } from "../catalogue";
import { linkedPair, type FromWindow, type Shown } from "../link";
import { TranslateWindow } from "./translate-window";

const entry = (
  id: string,
  english: string,
  more: Partial<Entry> = {},
): Entry => ({
  id,
  english,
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

afterEach(cleanup);

function open(catalogue: Catalogue | null = CATALOGUE) {
  const links = linkedPair();
  const sent: FromWindow[] = [];
  links.probe.listen((message) => sent.push(message));
  const onLanguage = vi.fn();
  render(
    <TranslateWindow
      link={links.window}
      languages={["cs", "sk"]}
      language="sk"
      catalogue={catalogue}
      onLanguage={onLanguage}
    />,
  );
  const show = (texts: Shown[]) =>
    act(() => links.probe.send({ type: "screen", texts }));
  return { links, sent, show, user: userEvent.setup() };
}

test("asks the launcher for its screen and tells it the language", () => {
  const { sent } = open();

  expect(sent).toEqual([{ type: "here" }, { type: "language", code: "sk" }]);
  screen.getByText("Waiting for the launcher's window");
  screen.getByText("2 of 6 translated · 33 %");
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

test("shows a counted text by its forms when it is open", async () => {
  const { show, user } = open();
  show(SCREEN);

  await user.click(screen.getByRole("button", { name: /hours played/ }));

  const opened = screen.getByRole("group", { name: "# hours played" });
  expect(opened.textContent).toContain("# hour played");
  expect(opened.textContent).toContain("# hours played");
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
