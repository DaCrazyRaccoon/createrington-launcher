import { beforeEach, describe, expect, test } from "vitest";
import { recordsOf, type Records } from "./record";
import { seenIn } from "./scan";

let records: Records;

function draw(html: string) {
  document.body.innerHTML = html;
}

function note(id: string, output: string, values = {}) {
  records.note({ id, values, output });
}

function found(regions = [{ selector: "aside", label: "Sidebar" }]) {
  return seenIn(document.body, records, regions).map(
    ({ id, kind, place }) => `${id} ${kind} ${place.key}`,
  );
}

beforeEach(() => {
  records = recordsOf();
});

describe("seenIn", () => {
  test("finds texts, labels and placeholders in the order of the page", () => {
    note("title", "Saves");
    note("search", "Search the worlds");
    note("refresh", "Refresh the worlds");
    note("gone", "Not drawn anywhere");
    draw(`
      <h1>Saves</h1>
      <input placeholder="Search the worlds" />
      <button aria-label="Refresh the worlds"><svg></svg></button>
      <p>Createrington</p>
    `);

    expect(found()).toEqual([
      "title text page",
      "search text page",
      "refresh spoken page",
    ]);
  });

  test("counts a text only a screen reader gets as spoken", () => {
    note("described", "Settings of the launcher");
    draw(`<p class="sr-only">Settings of the launcher</p>`);

    expect(found()).toEqual(["described spoken page"]);
  });

  test("finds a text whose own element has no box, and names the one that has", () => {
    note("join", "Join");
    draw(`<button><span style="display: contents">Join</span></button>`);

    const seen = seenIn(document.body, records);
    expect(seen.map((one) => one.id)).toEqual(["join"]);
    expect(seen[0].element.tagName).toBe("BUTTON");
  });

  test("tells a label from the text inside an element", () => {
    note("servers", "Servers");
    note("join", "Join");
    draw(`<section aria-label="Servers"><button>Join</button></section>`);

    expect(
      seenIn(document.body, records).map((one) => [one.id, one.label]),
    ).toEqual([
      ["servers", true],
      ["join", false],
    ]);
  });

  test("leaves out what is not drawn", () => {
    note("title", "Saves");
    draw(`<div hidden><h1>Saves</h1></div>`);

    expect(found()).toEqual([]);
  });

  test("finds a sentence that reaches the page in pieces", () => {
    note("needs", "<0>Create and Jade</0> require it and may stop working.");
    note("cancel", "Cancel");
    draw(`
      <p><span>Create and Jade</span> require it and may stop working.</p>
      <button>Cancel</button>
    `);

    const seen = seenIn(document.body, records);
    expect(seen.map((one) => one.id)).toEqual(["needs", "cancel"]);
    expect(seen[0].element.tagName).toBe("P");
  });

  test("lists both texts when two read the same", () => {
    note("heading", "Reset");
    note("button", "Reset");
    draw(`<h2>Reset</h2>`);

    expect(found()).toEqual(["heading text page", "button text page"]);
  });

  test("says what a text sits in", () => {
    note("play", "Play");
    note("library", "Library");
    note("title", "Settings");
    note("folders", "Folders");
    note("saved", "Settings saved");
    note("sort", "Newest");
    draw(`
      <div aria-hidden="true">
        <aside><a>Library</a></aside>
        <main><button>Play</button></main>
      </div>
      <div role="dialog" aria-labelledby="t">
        <h2 id="t">Settings</h2>
        <p>Folders</p>
      </div>
      <ol><li data-sonner-toast><b>Settings saved</b></li></ol>
      <div role="menu"><div role="menuitem">Newest</div></div>
    `);

    expect(found()).toEqual([
      "library text behind",
      "play text behind",
      "title text dialog:Settings",
      "folders text dialog:Settings",
      "saved text toast",
      "sort text menu",
    ]);
  });

  test("tells a named part of the window from the page", () => {
    note("play", "Play");
    note("library", "Library");
    draw(`<aside><a>Library</a></aside><main><button>Play</button></main>`);

    const seen = seenIn(document.body, records, [
      { selector: "aside", label: "Sidebar" },
    ]);
    expect(seen.map((one) => one.place)).toEqual([
      { key: "region:Sidebar", label: "Sidebar", closed: true, passing: false },
      { key: "page", label: "Page", closed: false, passing: false },
    ]);
  });
});
