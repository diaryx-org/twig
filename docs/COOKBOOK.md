---
part_of: '[Twig](/README.md)'
---
# Twig Cookbook — `jq`/`sed` for documents

Twig treats a document the way `jq` treats JSON: locate a node, then act on it.
Four verbs cover almost everything, and they compose over Markdown, Djot, HTML,
and XML with the same selectors.

| verb        | role                          | mutates? |
|-------------|-------------------------------|----------|
| `query`     | **locate** — find nodes       | no       |
| `edit`      | **splice** — one lossless edit| in place |
| `filter`    | **prune** — drop node families| in place |
| `convert`   | whole-document format / AST   | no       |

Every `edit`/`filter` writes back in place; add `--dry-run` to print instead.
Read from stdin with `-` (requires an explicit `-i`, since there's no extension
to sniff). All examples below were run against the real binary.

> Examples use `twig`; if you haven't installed it, use `cargo run --release --`.

---

## The selector language

A selector is a chain of steps, each `kind` plus optional refinements:

```
heading                     every heading
heading[level=2]            H2s only
heading("Status")           heading whose text contains "Status"
link[dest^="http"]          external links (prefix match)
code[lang=zig]              fenced code, language zig
item[2]                     the 2nd match (0-based nth shorthand)
list > item("dishes")       direct-child combinator
```

Attribute operators: `[k]` present · `[k=v]` equals · `^=` prefix · `$=` suffix ·
`*=` substring · `~=` word. Pseudos: `:nth(k)`, `:contains("…")`. Combinators:
whitespace = descendant, `>` = direct child.

**Kind aliases** save typing: `code` matches `code_block`, `list` matches
`bullet_list`/`ordered_list`. Otherwise kinds are the AST tag names (`heading`,
`para`, `link`, `image`, `block_quote`, `table`, `directive`, …); run
`twig convert -o ast <file>` to see them all.

---

## 1. Inspect (read-only)

```sh
twig query doc.md heading                 # document outline
twig query doc.md 'heading[level=2]'      # just the H2s
twig query doc.md 'link[dest^="http"]'    # every external link
twig query doc.md 'code[lang=zig]'        # every zig code block
twig query doc.md image                   # every image
twig convert -o ast doc.md                # dump the whole tree as JSON
twig lang table doc.md                    # the same, as one pre-order row per node
```

Output is one `[index.path]  kind  "preview"` line per match:

```
[1]     heading "Twig"
[5]     heading "Status"
```

That `[5]` path feeds straight into `edit` — copy it verbatim.

---

## 2. Restructure (lossless edits)

The headline feature: an edit rewrites **only the matched node's bytes** and
leaves the rest of the file untouched — no reflow, no reformat.

```sh
# Demote a heading: `# Status` -> `## Status`, everything else byte-identical
twig edit doc.md --replace 'heading("Status")' '## Status'

# Rename a heading's text but keep its level and syntax
twig edit doc.md --replace-content 'heading("Status")' 'Project Status'

# Insert a paragraph after a heading
twig edit doc.md --insert-after 'heading("Intro")' $'\nWelcome.\n'

# Insert a list item at any position (2nd child here; use a large index to
# append). Include the trailing newline; Twig handles the line separator.
twig edit doc.md --insert-child 'list' 1 $'- inserted item\n'

# Delete a node (also tidies the surrounding blank lines)
twig edit doc.md --delete 'heading("Draft")'

# Peel a wrapper, keeping its contents (e.g. a ::: container)
twig edit doc.md --unwrap 'directive[name=note]'
```

`twig get` prints a node as the document spells it, and an edit whose text is
`-` reads it from stdin. Between them goes any tool that edits the language
inside: here [fig](https://github.com/diaryx-org/fig) sets a field of the
frontmatter, keeping its comments.

```sh
twig get --content doc.md metadata |
  fig --lang yaml set - status done |
  twig edit doc.md --replace-content metadata -
```

`get` ends what it prints with one newline and `edit` drops one, so a node
piped straight back is unchanged.

A `<path>` is **either** a dot-path (`0.3.1`) **or** a selector that matches
**exactly one** node. An ambiguous selector refuses to guess:

```
$ twig edit doc.md --replace 'heading' 'X'
error: selector 'heading' is ambiguous — 2 nodes match. Refine it, add
:nth(k), or use an index path:
[0]     heading "H1"
[1]     heading "H2"
```

Refine it (`heading("Status")`, `heading[level=2]`, `heading[0]`) or use the
index path.

---

## 3. Prune (drop node families)

```sh
# Strip every image from a file
twig filter doc.md --drop image

# Strip every code block
twig filter doc.md --drop code_block

# Publish only the "public" audience: drop all :::vis blocks except the
# public one, and unwrap the survivor so the marker disappears too
twig filter doc.md --directives \
  --drop 'directive[name=vis]' --keep 'directive[class~=public]' --unwrap
```

`filter` re-parses until it converges, so it cleans up cleanly even where a
single `edit` wouldn't (see Gotchas).

---

## 4. Cross-format

```sh
twig convert doc.md                       # -> HTML (default)
twig convert -i gfm README.md             # as GitHub-Flavored Markdown
twig convert -i commonmark --math doc.md  # strict CommonMark, plus math
twig convert -o canonical doc.md          # round-trip back to Markdown
twig convert -o canonical feed.xml        # any format with a serializer
twig identify mystery.txt                 # detect the format
```

---

## 5. Batch & compose

Twig has no built-in globbing or piping between nodes — use the shell:

```sh
# Strip images from every post (in place)
for f in posts/*.md; do twig filter "$f" --drop image; done

# Pipe through stdin (no in-place write; prints result)
cat draft.md | twig edit -i markdown - --replace-content 'heading' 'Hello'

# Extract every external link across a repo, tagged by file
for f in **/*.md; do
  twig query "$f" 'link[dest^="http"]' | sed "s|^|$f: |"
done
```

---

## 6. Formats twig does not compile in

A format twig does not know is a **helper**: any executable that reads one
JSON request per line on stdin and answers one per line on stdout. Name it in
a `languages` file — `.twig/languages` here or in a parent directory, or
`~/.config/twig/languages` — one per line: its name, its extensions (`a,b`,
or `-` for none), and its command.

```sh
# .twig/languages
org   org   ~/bin/org-helper
```

```sh
twig convert notes.org                    # the extension reaches the helper
twig convert -i org -o markdown notes.org # so does its name
twig convert --lang org notes.txt         # --lang for any other file
twig lang list                            # compiled formats and helpers
twig lang check org notes.org             # load it: samples parse and print
twig lang check djot2 --against djot a.dj # a twin, held to what it twins
twig lang check -- ./my-helper --flag     # a helper not yet in the file
```

A helper answers `{"op":"describe"}` with its description,
`{"op":"parse","dialect":…,"features":[…],"input":…}` with a node table, and,
if it writes, `{"op":"print","dialect":…,"features":[…],"table":{…}}` with the
source — each with `{"ok":true,…}` or `{"ok":false,"message":…}`.
`twig lang table <file>` prints the table a compiled format produces for a
file, which is what a helper for the same syntax should produce too.

A helper that **authors** describes `"caps":{"author":true}` and a `syntax`:
the spellings its editing gestures write, in the JSON `twig lang syntax
<format>` prints for a compiled format. Its syntax's `renderers` name what it
answers through `{"op":"render","which":…,…}` — a literal (`render_text`), a
fragment (`render_block`), whether a `<…>` run is an autolink
(`spells_autolink`). Loading it runs every gesture its syntax offers over its
samples, and refuses it with the first one that does not do what it says.

A helper may declare **features** — switches its parser reads, like
Markdown's `--math` — each with a `syntax` patch for what it changes, and
**sets**, each a named list of them that is a format of its own:

```json
{"name": "wiki", "caps": {"write": true, "author": true},
 "syntax": {"heading_marker": "=", "…": "…"},
 "features": [{"name": "math", "syntax": {"text_escapes": "…$"}}],
 "sets": [{"name": "wiki-math", "features": ["math"]}],
 "samples": ["= Title\n", {"text": "$x$\n", "features": ["math"]}]}
```

`twig lang check wiki` and `twig lang list` list both. A set is reached by
its name or its extensions like any format (`-i wiki-math`, or a file the
set's extension names), and a feature over any row by `--feature`:

```bash
twig convert --feature math page.wiki    # the wiki row, plus math
twig convert -i wiki-math page.wiki      # the same, by its set
twig convert --feature math notes.md     # Markdown's are features too: --math
```

---

## Notes

- **`edit` takes exactly one node.** By design — an ambiguous selector errors
  rather than editing all matches. Loop in the shell for many.
