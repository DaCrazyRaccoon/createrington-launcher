import { describe, expect, test } from "vitest";
import { isWebLink, linkLabel } from "./web-link";

const ADDRESSES: [string, boolean][] = [
  ["https://example.com", true],
  ["https://example.com/path?a=1&b=2#part", true],
  ["https://example.com:8443/", true],
  ["https://sub.example-site.com/a_(b)", true],
  ["http://example.com", false],
  ["HTTPS://example.com", false],
  [" https://example.com", false],
  ["https://", false],
  ["https:///path", false],
  ["https://user@example.com/", false],
  ["https://exämple.com/", false],
  ["https://example.com/a b", false],
  ["https://example.com/a\nb", false],
  ['https://example.com/"', false],
  ["https://example.com/'", false],
  ["https://example.com/<", false],
  ["https://example.com/>", false],
  ["https://example.com/`", false],
  ["https://example.com\\@evil.example/", false],
  ["javascript:alert(1)", false],
  ["data:text/html,x", false],
  ["file:///C:/x.exe", false],
  ["//example.com", false],
  ["", false],
];

describe("isWebLink", () => {
  test.each(ADDRESSES)("%j is %j", (address, expected) => {
    expect(isWebLink(address)).toBe(expected);
  });
});

describe("linkLabel", () => {
  test("drops the scheme of a web address", () => {
    expect(linkLabel("https://example.com/a")).toBe("example.com/a");
  });

  test("keeps any other address as it is", () => {
    expect(linkLabel("http://example.com/a")).toBe("http://example.com/a");
  });
});
