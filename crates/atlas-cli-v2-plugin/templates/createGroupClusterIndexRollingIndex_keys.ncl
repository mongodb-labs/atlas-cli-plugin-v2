let command_input = import "nickelfs://command_input.json" in

{
  operation_id | not_exported = "createGroupClusterIndexRollingIndex",
  api_version | not_exported = "2023-01-01",
  input | not_exported = {
    key | Array String | doc "Index keys in `field:type` format, e.g. `property_type:1`.",
  },
  url_parameters = command_input.url_parameters,
  query_parameters = command_input.query_parameters,
  request =
    command_input.request
    & {
      keys | default =
        std.array.map
          (fun key =>
            let parts = std.string.split ":" key in
            if std.array.length parts != 2
               || std.array.first parts == ""
               || std.array.last parts == "" then
              std.fail
                "index key `%{key}` must be in `field:type` format, e.g. `property_type:1`"
            else
              std.record.insert (std.array.first parts) (std.array.last parts) {}
          )
          input.key,
    },
}
