import { useState } from "react";
import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import type { Entry } from "../catalogue";
import { blankOf, countedOf, shapeOf, type Counted } from "../counted";
import type { Values } from "../probe/record";
import { CountedEditor } from "./counted-editor";

const HOURS = "{amount, plural, one {# hour played} other {# hours played}}";
const TO_DOWNLOAD =
  "{fileCount, plural, one {# file, {size} to download} other {# files, {size} to download}}";
const IMPORTED =
  "{files, plural, one {{added} of # file will be imported} other {{added} of # files will be imported}}";
const IMPORTED_SK =
  "{added, plural, one {# z {files, plural, one {# súboru} other {# súborov}} bude importovaný} few {# z {files, plural, one {# súboru} other {# súborov}} budú importované} other {# z {files, plural, one {# súboru} other {# súborov}} bude importovaných}}";
const PACKS =
  "{resourcePacks, plural, one {# resource pack} other {# resource packs}}, {shaders, plural, one {# shader} other {# shaders}}";
const REQUIRE =
  "<0>{more, plural, one {{first} and # more} other {{first} and # more}}</0> require it.";

afterEach(cleanup);

function open(
  english: string,
  { translation = "", values = [] as Values[] } = {},
) {
  const entry: Entry = {
    id: "text",
    english,
    context: null,
    notes: [],
    files: [],
    translation,
  };
  const shape = shapeOf(english);
  if (!shape) throw new Error("not counted");
  const typed: Counted[] = [];
  const onNext = vi.fn();

  function Opened() {
    const [model, setModel] = useState(
      () => (translation && countedOf(translation)) || blankOf(shape!),
    );
    return (
      <CountedEditor
        entry={entry}
        shape={shape!}
        model={model}
        language="sk"
        screen={values}
        onChange={(next) => {
          typed.push(next);
          setModel(next);
        }}
        onNext={onNext}
      />
    );
  }

  render(<Opened />);
  const box = (name: string) =>
    screen.getByRole<HTMLTextAreaElement>("textbox", { name });
  const under = (name: string) =>
    box(name).parentElement?.querySelector("p")?.textContent ?? "";
  const last = () => typed[typed.length - 1];
  return { box, under, last, onNext, user: userEvent.setup() };
}

test("gives a text that counts by one number a box per form of the language", () => {
  const { box, under } = open(HOURS, { values: [{ amount: 12 }] });

  expect(
    screen.getAllByRole("textbox").map((one) => one.getAttribute("aria-label")),
  ).toEqual([
    "The sentence for 1",
    "The sentence for 2, 3, 4",
    "The sentence for 0, 5, 6 …",
  ]);
  expect(box("The sentence for 1").placeholder).toBe("# hour played");
  expect(box("The sentence for 2, 3, 4").placeholder).toBe("");
  expect(under("The sentence for 0, 5, 6 …")).toBe(
    "Stays English until it is typed: 12 hours played",
  );
  expect(document.activeElement).toBe(box("The sentence for 1"));
  expect(
    screen.queryByRole("group", { name: "The sentence changes with" }),
  ).toBeNull();
});

test("says under each box what it makes, and that an empty box uses the last one", async () => {
  const { box, under, last, user } = open(HOURS, { values: [{ amount: 12 }] });

  await user.type(box("The sentence for 0, 5, 6 …"), "# hodín");

  expect(under("The sentence for 0, 5, 6 …")).toBe(
    "Makes 12 hodín (on screen now)",
  );
  expect(under("The sentence for 2, 3, 4")).toBe("Uses the last box: 3 hodín");
  expect(last()).toEqual({
    by: "amount",
    parts: {},
    sentence: { amount: { other: "# hodín" } },
  });
});

test("goes from box to box with Enter, and on to the next text after the last", async () => {
  const { box, onNext, user } = open(HOURS);

  await user.keyboard("{Enter}");
  expect(document.activeElement).toBe(box("The sentence for 2, 3, 4"));
  await user.keyboard("{Enter}");
  expect(onNext).not.toHaveBeenCalled();
  await user.keyboard("{Enter}");
  expect(onNext).toHaveBeenCalledOnce();
});

test("puts the number and a value into the box that was typed in last", async () => {
  const { box, user } = open(TO_DOWNLOAD, {
    values: [{ fileCount: 2, size: "18 MB" }],
  });
  const few = box("The sentence for 2, 3, 4");

  await user.click(few);
  await user.click(screen.getByRole("button", { name: "#" }));
  await user.type(few, " a ");
  await user.click(screen.getByRole("button", { name: "{size}" }));

  expect(few.value).toBe("# a {size}");
  expect(document.activeElement).toBe(few);
  expect(few.selectionStart).toBe(10);
  expect(box("The sentence for 1").value).toBe("");
});

test("marks the box that lost a value and says which one", async () => {
  const { box, user } = open(TO_DOWNLOAD);

  await user.type(box("The sentence for 2, 3, 4"), "# x");

  expect(box("The sentence for 2, 3, 4").getAttribute("aria-invalid")).toBe(
    "true",
  );
  expect(box("The sentence for 1").getAttribute("aria-invalid")).toBe("false");
  within(screen.getByRole("status")).getByText(
    "{size} is missing from the box for 2, 3, 4. The launcher puts something there, so the translation needs it too.",
  );
});

test("opens a translation of the file in its boxes, with the words of the other number", () => {
  const { box, under } = open(IMPORTED, {
    translation: IMPORTED_SK,
    values: [{ added: 3, files: 5 }],
  });

  expect(box("Words for {files} for 1").value).toBe("# súboru");
  expect(box("Words for {files} for 2, 3, 4").value).toBe("");
  expect(box("Words for {files} for 0, 5, 6 …").value).toBe("# súborov");
  expect(box("The sentence for 2, 3, 4").value).toBe(
    "# z {files} budú importované",
  );
  expect(under("The sentence for 2, 3, 4")).toBe(
    "Makes 3 z 5 súborov budú importované (on screen now)",
  );
  expect(
    screen
      .getByRole("button", { name: "{added}" })
      .getAttribute("aria-pressed"),
  ).toBe("true");
  expect(
    screen.getAllByRole("definition").map((made) => made.textContent),
  ).toEqual([
    "3 z 5 súborov budú importované",
    "1 z 1 súboru bude importovaný",
    "1 z 5 súborov bude importovaný",
    "5 z 5 súborov bude importovaných",
  ]);
});

test("takes an apostrophe as a letter: written twice before the number, shown once", async () => {
  const { box, under, last, user } = open(HOURS, { values: [{ amount: 12 }] });
  const other = box("The sentence for 0, 5, 6 …");

  await user.type(other, "x'# y'z");

  expect(other.value).toBe("x'# y'z");
  expect(last().sentence.amount.other).toBe("x''# y'z");
  expect(under("The sentence for 0, 5, 6 …")).toBe(
    "Makes x'12 y'z (on screen now)",
  );

  await user.click(screen.getByRole("button", { name: "In the file" }));
  screen.getByText("{amount, plural, other {x''# y'z}}");
});

test("offers the sentence every value of a text the launcher does not show", () => {
  open(TO_DOWNLOAD);

  expect(
    within(screen.getByRole("group", { name: "The sentence changes with" }))
      .getAllByRole("button")
      .map((one) => one.textContent),
  ).toEqual(["{fileCount}", "{size}"]);
});

test("lets the sentence change with another number the launcher gives, which gives the first words of its own", async () => {
  const { box, last, user } = open(IMPORTED, {
    values: [{ added: 3, files: 5 }],
  });
  const switches = within(
    screen.getByRole("group", { name: "The sentence changes with" }),
  );

  expect(switches.getAllByRole("button").map((one) => one.textContent)).toEqual(
    ["{files}", "{added}"],
  );
  expect(screen.queryByRole("group", { name: "Words for {files}" })).toBeNull();
  expect(screen.queryByText("What it makes")).toBeNull();

  await user.click(switches.getByRole("button", { name: "{added}" }));

  expect(last().by).toBe("added");
  screen.getByRole("group", { name: "Words for {files}" });
  screen.getByText("What it makes");
  expect(box("Words for {files} for 0, 5, 6 …").placeholder).toBe("#");
  expect(screen.getByRole("button", { name: "{files}", pressed: false }));
  expect(
    screen.queryByRole("button", { name: "{added}", pressed: false }),
  ).toBeNull();
});

test("gives two counted things words each and one sentence that joins them", async () => {
  const { box, under, user } = open(PACKS);

  expect(box("The sentence").placeholder).toBe("{resourcePacks}, {shaders}");
  expect(box("Words for {shaders} for 1").placeholder).toBe("# shader");

  await user.type(box("Words for {shaders} for 0, 5, 6 …"), "# x");
  await user.type(box("The sentence"), "{{shaders} + {{resourcePacks}");

  expect(under("Words for {shaders} for 2, 3, 4")).toBe(
    "Uses the last box: 3 x",
  );
  expect(under("The sentence")).toBe("Makes 5 x + 5 …");
});

test("shows the braces the boxes make, once the last box of every group is filled", async () => {
  const { box, user } = open(HOURS);

  await user.click(screen.getByRole("button", { name: "In the file" }));
  screen.getByText(
    "Nothing yet: the last box of every group has to be filled.",
  );

  await user.type(box("The sentence for 1"), "# hodina");
  await user.type(box("The sentence for 0, 5, 6 …"), "# hodín");

  screen.getByText("{amount, plural, one {# hodina} other {# hodín}}");
  await user.click(
    screen.getByRole("button", { name: "Hide the file's form" }),
  );
  expect(screen.queryByText(/amount, plural/)).toBeNull();
});

test("puts the marks of an element around the selected words, and shows them in bold", async () => {
  const { box, user } = open(REQUIRE, {
    values: [{ more: 2, first: "Create" }],
  });
  const few = box("The sentence for 2, 3, 4");

  await user.type(few, "{{first} + # x.");
  few.setSelectionRange(0, 11);
  await user.click(screen.getByRole("button", { name: "<0>…</0>" }));

  expect(few.value).toBe("<0>{first} + #</0> x.");
  const made = few.parentElement?.querySelector("p");
  expect(made?.textContent).toBe("Makes Create + 2 x. (on screen now)");
  expect(made?.querySelector("b b")?.textContent).toBe("Create + 2");
});
