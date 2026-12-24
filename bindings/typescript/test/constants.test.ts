// The codes in src/types.ts are written by hand, and so is the C header they
// come from (bindings/c/include/twig.h): each one is in the header, under its
// `TWIG_*` name, with the same value.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { Fidelity, Format, MarkdownFlags, Status } from "../src/types.ts";

const header = readFileSync(new URL("../../c/include/twig.h", import.meta.url), "utf8");

/** `HtmlElements` as the header spells it, `HTML_ELEMENTS`. */
function upper(name: string): string {
  if (name === "AsciiDoc" || name === "CommonMark") return name.toUpperCase();
  return name.replace(/([a-z])([A-Z])/g, "$1_$2").toUpperCase();
}

function code(name: string): number | undefined {
  const m = header.match(new RegExp(`^\\s*(?:#define )?${name}\\s*=?\\s*(?:\\((\\d+)u? << (\\d+)\\)|(\\d+))`, "m"));
  if (!m) return undefined;
  return m[3] === undefined ? Number(m[1]) << Number(m[2]) : Number(m[3]);
}

const tables: [string, Record<string, number>][] = [
  ["TWIG_FORMAT_", Format],
  ["TWIG_MD_", MarkdownFlags],
  ["TWIG_STATUS_", Status],
  ["TWIG_FIDELITY_", Fidelity],
];
for (const [prefix, table] of tables) {
  test(`${prefix}* match twig.h`, () => {
    for (const [name, value] of Object.entries(table)) {
      assert.equal(code(prefix + upper(name)), value, prefix + upper(name));
    }
  });
}
