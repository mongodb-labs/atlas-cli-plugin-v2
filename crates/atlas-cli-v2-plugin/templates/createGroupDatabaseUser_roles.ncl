let command_input = import "nickelfs://command_input.json" in

{
  operation_id | not_exported = "createGroupDatabaseUser",
  api_version | not_exported = "2023-01-01",
  input | not_exported = {
    role | Array String | doc "Roles in `roleName@databaseName` format, e.g. `readWrite@admin`. Replaces the user's roles." | optional,
    scope | Array String | doc "Scopes in `resourceName@resourceType` format, e.g. `Cluster0@CLUSTER`. Replaces the user's scopes." | optional,
  },
  url_parameters = command_input.url_parameters,
  query_parameters = command_input.query_parameters,
  request =
    command_input.request
    & (
      if std.record.has_field "role" input then
        {
          roles | default =
            std.array.map
              (fun role =>
                let parts = std.string.split "@" role in
                if std.array.length parts != 2
                   || std.array.first parts == ""
                   || std.array.last parts == "" then
                  std.fail
                    "role `%{role}` must be in `roleName@databaseName` format, e.g. `readWrite@admin`"
                else
                  {
                    roleName = std.array.at 0 parts,
                    databaseName = std.array.at 1 parts,
                  })
              input.role,
        }
      else
        {}
    )
    & (
      if std.record.has_field "scope" input then
        {
          scopes | default =
            std.array.map
              (fun scope =>
                let parts = std.string.split "@" scope in
                if std.array.length parts != 2
                   || std.array.first parts == ""
                   || std.array.last parts == "" then
                  std.fail
                    "scope `%{scope}` must be in `resourceName@resourceType` format, e.g. `Cluster0@CLUSTER`"
                else
                  {
                    name = std.array.at 0 parts,
                    type = std.array.at 1 parts,
                  })
              input.scope,
        }
      else
        {}
    )
}
