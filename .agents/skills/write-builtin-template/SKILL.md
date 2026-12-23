---
name: write-builtin-template
description: Use when adding or modifying a built-in Nickel request template in crates/atlas-cli-v2-plugin/templates/, or when a ticket asks to "add built-in template for <operationId>". Covers the template contract, the typed-input sizing rule, command_input wiring, and required tests.
---

# Writing built-in templates

The built-in Nickel request templates live in
`crates/atlas-cli-v2-plugin/templates/`. Each file becomes one L2 command
surface; the codegen macro consumes them to generate the CLI.

## Templates define a command's defaults

A template is a named preset for one operation. At the CLI level the user
selects it with `--template <name>` and supplies its declared inputs with
repeated `--template-parameter <key>=<value>` flags:

```
atlas v2 clusters update \
  --template updateGroupCluster_2024-10-23 \
  --template-parameter tag=env=prod \
  --template-parameter tag=team=backend \
  --file request.json
```

The template's contribution is exactly this:

- Its **typed inputs** (with their `doc` strings) become the
  `--template-parameter` surface for that preset.
- Its **Nickel `| default = …` annotations on inputs** become the command's
  default values: a parameter with a default is optional, and the default
  applies unless overridden. A preset can also hardcode values directly in
  its request expression, which the command input can still override.
- An operation may have **several templates** — the hierarchy model's
  template lists — each a different preset of defaults and exposed
  parameters for the same command.

Whatever the template does not declare rides the command input: `--file`
content and the generic flags, collected by the CLI and overlaid on the
template's request (template values first, file overrides, flags override
the file).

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

## Inferring the L2 command from the operation id

Templates attach to operations, so the workflow starts from the
`operation_id` and recovers the v1 L2 command:

1. Search `mongodb/mongodb-atlas-cli` for the operation id. The generated L1
   form is `atlas api <tag> <shortId>` (e.g. `atlas api rollingIndex
   createRollingIndex`); the curated L2 command shows up via the SDK request
   type it uses (search for the body schema, e.g.
   `DatabaseRollingIndexRequest`).
2. Note that mapping is many-to-one and one-to-many: several v1 commands can
   collapse onto one operation id (`atlas clusters pause`/`start` both map
   to `updateGroupCluster`), and legacy `atlas api` forms duplicate their
   curated twins.
3. The v1 command's flags are the curation reference: which fields to
   expose, their flag formats, and their validation.

Worked example — the first builtin template:

- `createGroupClusterIndexRollingIndex` → v1
  `atlas clusters indexes create [indexName] --clusterName … --db …
  --collection … [--key field:type]… [--sparse] [--file]`, built on
  `DatabaseRollingIndexRequest`.
- v1's `indexKeys()` splits each key on `:` and rejects anything that isn't
  exactly two parts — the same validation the template expresses as
  `std.array.length parts != 2 → std.fail`, and the same `field:type` flag
  format documented in the input's `doc` string.
- The `--sparse` and `--file` flags ride the command input channel in v2.

The merged v1-command-to-operation-id inventory and the prioritized list of
templates to build live in the research doc "AtlasCLI v2: Which builtin
templates should we focus first?" (the CLOUDP-484543 curation).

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
- File name: `<operationId>_<templateName>.ncl`. The suffix is always a
  semantic template name — never the API version, which lives inside the
  template's `api_version` field. All operations are expected to have
  multiple templates, each a named preset; the stem is the template's
  identifier, what the user passes to `--template`
  (`createGroupClusterIndexRollingIndex_keys.ncl` is the keys preset).

## The input rule: scalars come for free

**By default, a command is auto-generated from the spec: query string
parameters, path parameters, and every request-body value reachable by a
flat flag path.** A body like `{ "a": true, "b": { "c": 1, "d": "hi" } }`
generates `--a`, `--b-c`, `--b-d`. What gets flags:

- scalar types — fine
- nested objects — fine (flattened into path flags)
- arrays of scalar types — fine
- **arrays of objects — no flags are generated for these**

Arrays of objects are the primary reason templates exist: a flat flag path
cannot express a repeated structure, so the template declares the array as
an `Array String` input, defines the flag format in its `doc` string, and
transforms each entry into the object the API wants. A secondary reason is
logic: some values must be set together or derived from one another, and
plain flags cannot express that. A template never redeclares anything the
auto-generated command already covers; doing so duplicates flags the
framework provides for free.

Typed template inputs exist only for what auto-generation cannot express:
**arrays of objects** assembled from flat flag strings, and defaults a
preset wants to contribute.

The reasoning:

- Simple-typed body fields (`mongoDBMajorVersion: "8.0"`, `paused: true`,
  `tags` as an array of strings) are auto-generated flags; the CLI
  collects them into the command input, which overlays the template's
  request through the `command_input.request & { … }` merge. Declaring
  them as `--template-parameter` inputs would duplicate a channel the
  framework already provides. (A preset that wants to *fix* a scalar
  doesn't declare an input for it — it hardcodes the value in its request
  expression, where the command input can still override it.)
- Structured values (arrays of objects) cannot be flat flags. The
  template's job is exactly this transformation: repeated
  `--template-parameter` flags in a flat string format become the object
  array the API wants. The rolling index template's `key` is the model —
  `--template-parameter key=field:type` flags become
  `"keys": [{ "field": "type" }, …]`.

So the sizing test for a new input field: *can the value be written as a
plain scalar flag or JSON in `--file`?* Then it comes for free — don't
declare it. *Is it an array of objects the user should express as repeated
`--template-parameter` flags, or a value that must drive or derive from
other values?* Then it belongs in the template.

## Logic: values that travel together

Auto-generated flags are independent; some requests aren't. When values
must be set together, derived from one another, or included only
conditionally, the template expresses that in its request computation.
The example fixture shows the pattern — one input driving a pair of body
fields:

```nickel
request =
  command_input.request
  & {
    example | default = input.example,
    ...
  }
  & (
    if input.backup then
      {
        backupEnabled | default = true,
        pitEnabled | default = true,
      }
    else
      {}
  )
```

Setting `--template-parameter backup=true` enables both `backupEnabled`
and `pitEnabled` together — something no combination of independent flags
can guarantee. The same mechanism covers derived values (one input
computed into several body fields) and conditional sections (fields that
only apply when another is set).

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

When the objects are keyed — tags, for example, are a set with one value
per key — also reject duplicate keys, rather than merging or silently
overwriting. Fold over the flag strings accumulating both the built array
and a seen-keys record, failing on a repeated key (see the
`updateGroupCluster_default` tags transform).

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
