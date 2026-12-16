# Spec cleanup

This module rewrites constructs in the Atlas `OpenAPI` spec that a code generator cannot use directly. Each rewrite is a fix in `fixes/`, listed in `fixes::all` and run in that order by `apply_all`.

## Fixes and quirks

- **Fixes** (`fixes/`) repair odd constructs that come from the annotations in MMS (the Atlas backend) or from translating the Java code to an `OpenAPI` spec. The result is valid but awkward, for example a `oneOf` next to an `allOf` that `openapiv3` cannot hold.
- **Quirks** (`fixes/quirks/`) deal with deviations from the `OpenAPI` spec, where the Atlas spec violates it or does something the spec does not allow, for example the `envelope` and `pretty` parameters.

Put a new step where its cause belongs.

## The root tests define the goal

The tests in `mod.rs` run `apply_all` on the real cached spec and assert what the cleaned spec must look like:

- `cleaned_spec_has_no_any_schemas`
- `cleaned_spec_has_no_composition_cycles`
- `cleaned_spec_has_no_discriminator_without_union`

When one of them fails, the spec contains a construct no fix handles yet. Add a new fix for it. Never change, loosen or skip a root test to make it pass. Set `SHOW_ALL=1` to list every violation instead of the first.

## Rules for a fix

A fix is surgical. It handles one construct and nothing else.

- **No overfixing.** It only acts on the exact shape it was written for. Check every condition: a schema with an extra key, a different `type` or a property named like a keyword (`allOf`, `discriminator`) must stay untouched. Add a "leaves schemas that must not change" test with these cases.
- **No data loss.** Every key, description, constraint and `$ref` in the input is still in the output, in the same place or an equivalent one. If a key is dropped, the fix must prove it is redundant (for example `type: object` next to an `allOf` that already says so). Test that the other keys survive.
- **Before and after in the doc comment.** The `///` comment on the fix has a side-by-side YAML diagram, before on the left and after on the right, after the intro sentence and before the "Only acts when" paragraph:

  ```yaml
  /// ```yaml
  /// allOf: [A, B]            allOf:
  /// oneOf: [C, D]              - A
  ///                            - B
  ///                            - oneOf: [C, D]
  /// ```
  ```

  Keep it minimal. Read `fixes/all_of_one_of.rs` for the reference.

Also:

- One fix per file, with unit tests in the same file. Register it in `fixes::all`.
- Order matters. If a fix needs the output of another, say so in its doc comment ("Run it before X").
