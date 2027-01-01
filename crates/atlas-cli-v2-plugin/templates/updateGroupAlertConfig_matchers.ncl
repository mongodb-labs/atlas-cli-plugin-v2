let command_input = import "nickelfs://command_input.json" in

{
  operation_id | not_exported = "updateGroupAlertConfig",
  api_version | not_exported = "2023-01-01",
  input | not_exported = {
    matcher | Array String | doc "Matchers in `field:operator:value` format, e.g. `TYPE_NAME:EQUALS:PRIMARY`. Replaces the config's matchers." | optional,
  },
  url_parameters = command_input.url_parameters,
  query_parameters = command_input.query_parameters,
  request =
    command_input.request
    & (
      if std.record.has_field "matcher" input then
        {
          matchers | default =
            std.array.map
              (fun matcher =>
                let parts = std.string.split ":" matcher in
                if std.array.length parts != 3
                   || std.array.at 0 parts == ""
                   || std.array.at 1 parts == ""
                   || std.array.at 2 parts == "" then
                  std.fail
                    "matcher `%{matcher}` must be in `field:operator:value` format, e.g. `TYPE_NAME:EQUALS:PRIMARY`"
                else
                  {
                    fieldName = std.array.at 0 parts,
                    operator = std.array.at 1 parts,
                    value = std.array.at 2 parts,
                  })
              input.matcher,
        }
      else
        {}
    )
}
