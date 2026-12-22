let command_input = import "nickelfs://command_input.json" in

{
  operation_id | not_exported = "updateGroupCluster",
  api_version | not_exported = "2024-10-23",
  input | not_exported = {
    tag | Array String | doc "Resource tags in `key=value` format, e.g. `env=prod`. Each key may only be set once. Replaces the cluster's tags." | optional,
  },
  url_parameters = command_input.url_parameters,
  query_parameters = command_input.query_parameters,
  request =
    command_input.request
    & (
      if std.record.has_field "tag" input then
        {
          tags | default =
            let fold =
              std.array.fold_left
                (fun acc tag =>
                  let parts = std.string.split "=" tag in
                  if std.array.length parts != 2
                     || std.array.first parts == ""
                     || std.array.last parts == "" then
                    std.fail
                      "tag `%{tag}` must be in `key=value` format, e.g. `env=prod`"
                  else if std.record.has_field (std.array.first parts) acc.seen then
                    std.fail
                      "duplicate tag key `%{std.array.first parts}`: each tag key may only be set once"
                  else
                    {
                      tags =
                        std.array.append
                          { key = std.array.first parts, value = std.array.last parts }
                          acc.tags,
                      seen = std.record.insert (std.array.first parts) true acc.seen,
                    })
                { tags = [], seen = {} }
                input.tag
            in
            fold.tags,
        }
      else
        {}
    ),
}
