---
name: write-builtin-template
description: Use when adding or modifying a built-in Nickel request template in crates/atlas-cli-v2-plugin/templates/, or when a ticket asks to "add built-in template for <operationId>". Covers the template contract, the typed-input sizing rule, command_input wiring, and required tests.
---

# Writing built-in templates

The built-in Nickel request templates live in
`crates/atlas-cli-v2-plugin/templates/`. Each file becomes one L2 command
surface; the codegen macro consumes them to generate the CLI.

## Ground truth: the Atlas OpenAPI spec

Every template is grounded in the pinned Atlas OpenAPI spec — the same one
`atlas-cli-v2-atlas-spec-provider` downloads (see `SPEC_URL_PREFIX` in its
`downloader.rs`). Before writing a template:

- Find the operation by `operationId` and read its path parameters, request
  body, and media types.
- Pick the **current GA version**: the media type without a sunset date
  (`x-sunset`). Older versions are on their way out; don't build on them.
- Curate from the operation's **writable** fields. Skip read-only fields
  (present in request bodies for legacy reasons but ignored on PATCH), and
  skip deprecated fields — build on their replacements instead (e.g. `tags`,
  not `labels`).
- The old Atlas CLI (`mongodb/mongodb-atlas-cli`, e.g.
  `internal/cli/clusters/`) is the L2 curation reference: what users actually
  reach for. Use it to decide which fields matter, not which fields exist.

## The template contract

The full contract lives in the templates crate docs
(`crates/atlas-cli-v2-templates/src/lib.rs`). The shape:

```nickel
let command_input = import "nickelfs://command_input.json" in

{
  operation_id | not_exported = "updateGroupCluster",
  api_version | not_exported = "2024-10-23",
  input | not_exported = {
    tag | Array String | doc "Resource tags in `key=value` format." | optional,
  },
  url_parameters = command_input.url_parameters,
  query_parameters = command_input.query_parameters,
  request =
    command_input.request
    & {
      tags | default = <transformed from input.tag>,
    },
}
```

- `operation_id` and `api_version` are `not_exported` metadata; the three
  outputs (`url_parameters`, `query_parameters`, `request`) are exported
  records.
- Every input field needs a `doc` string (it becomes the flag help text) and
  a type annotation.
- File name: `<operationId>_<apiVersion>.ncl`.

## The input rule: scalars come for free

**Typed template inputs exist only for values that need transformation —
arrays of objects assembled from flat flag strings. Scalar body fields are
never template inputs.**

The reasoning:

- Scalar fields (`mongoDBMajorVersion: "8.0"`, `paused: true`) are
  expressible as-is by generic flags and the `--file` channel. The CLI
  collects them into the command input, which overlays the template's
  request through the `command_input.request & { … }` merge. Declaring them
  as typed inputs duplicates a channel the framework already provides.
- Structured values (arrays of objects) cannot be typed by flat flags. The
  template's job is exactly this transformation: repeated flat flags in a
  string format become the object array the API wants. The rolling index
  template's `key` is the model — `key=field:type` flags become
  `"keys": [{ "field": "type" }, …]`.

So the sizing test for a new input field: *can the value be written as a
plain scalar flag or JSON in `--file`?* Then it comes for free — don't
declare it. *Is it an array of objects the user should express as repeated
flags?* Then declare it as `Array String`, define the flag format in the
`doc` string, and transform it in the request.

URL parameters (`groupId`, `clusterName`, …) also come for free: the CLI
knows the path template from the spec and fills `command_input.url_parameters`
(the project id from profile context, positionals from the command).

## Transformations and validation

A transformed input maps each flag string to one object. Parse strictly and
fail loudly — the rolling index's `key` shows the pattern:

```nickel
keys | default =
  std.array.map
    (fun key =>
      let parts = std.string.split ":" key in
      if std.array.length parts != 2
         || std.array.first parts == ""
         || std.array.last parts == "" then
        std.fail "index key `%{key}` must be in `field:type` format, e.g. `property_type:1`"
      else
        std.record.insert (std.array.first parts) (std.array.last parts) {})
    input.key
```

Repeat the exact format (`field:type`, `key=value`) in the field's `doc`
string; it is the flag's usage text.

## Tests

In `crates/atlas-cli-v2-plugin/tests/templates.rs`:

- `parses_every_builtin_template` sweeps this directory automatically — a
  new template must simply parse and satisfy the contract.
- Add an insta snapshot test rendering with every input supplied.
- Add a second snapshot with the minimal invocation (only required inputs —
  for a PATCH, an empty request body is often valid).
- If the template has a transformed input, add a rejection test asserting
  that malformed flag strings fail the render with a Nickel error naming
  the offending value.

Run `INSTA_UPDATE=always cargo test -p atlas-cli-v2-plugin --test templates`
once to generate snapshots, then verify a clean run.

## Process

One CLOUDP ticket per template: branch named after the ticket, template +
tests in one commit, PR referencing the ticket.
