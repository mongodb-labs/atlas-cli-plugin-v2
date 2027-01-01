let command_input = import "nickelfs://command_input.json" in

{
  operation_id | not_exported = "createGroupCustomDbRoleRole",
  api_version | not_exported = "2023-01-01",
  input | not_exported = {
    privilege | Array String | doc "Privileges in `action@database.collection` format, e.g. `FIND@databaseName.collectionName`; a bare `action` applies cluster-wide. Replaces the role's privileges." | optional,
    inheritedRole | Array String | doc "Inherited roles in `roleName@databaseName` format, e.g. `read@databaseName`. Replaces the role's inherited roles." | optional,
  },
  url_parameters = command_input.url_parameters,
  query_parameters = command_input.query_parameters,
  request =
    command_input.request
    & (
      if std.record.has_field "privilege" input then
        {
          actions | default =
            std.array.map
              (fun privilege =>
                # Nickel's split drops trailing empty parts, so a round-trip
                # join is the reliable way to catch separators with nothing
                # after them (`FIND@`, `FIND@db.`).
                let parts = std.string.split "@" privilege in
                if std.string.join "@" parts != privilege
                   || std.array.length parts == 2
                      && (std.array.at 0 parts == "" || std.array.at 1 parts == "")
                   || std.array.length parts > 2 then
                  std.fail
                    "privilege `%{privilege}` must be in `action@database.collection` format, e.g. `FIND@databaseName.collectionName`; a bare `action` applies cluster-wide"
                else if std.array.length parts == 1 then
                  { action = privilege, resources = [{}] }
                else
                  let scope = std.string.split "." (std.array.at 1 parts) in
                  if std.string.join "." scope != std.array.at 1 parts
                     || std.array.length scope == 2
                        && (std.array.at 0 scope == "" || std.array.at 1 scope == "")
                     || std.array.at 0 scope == ""
                     || std.array.last scope == "" then
                    std.fail
                      "privilege `%{privilege}` names an empty database or collection: use `action@databaseName` or `action@databaseName.collectionName`"
                  else if std.array.length scope == 1 then
                    {
                      action = std.array.at 0 parts,
                      resources = [{ db = std.array.at 0 scope }],
                    }
                  else
                    {
                      action = std.array.at 0 parts,
                      resources = [
                        {
                          db = std.array.at 0 scope,
                          # collection names may contain dots (e.g. fs.files),
                          # so only the first dot splits db from collection
                          collection = std.string.join "." (std.array.drop_first scope),
                        },
                      ],
                    })
              input.privilege,
        }
      else
        {}
    )
    & (
      if std.record.has_field "inheritedRole" input then
        {
          inheritedRoles | default =
            std.array.map
              (fun inherited =>
                let parts = std.string.split "@" inherited in
                if std.array.length parts != 2
                   || std.array.at 0 parts == ""
                   || std.array.at 1 parts == "" then
                  std.fail
                    "inherited role `%{inherited}` must be in `roleName@databaseName` format, e.g. `read@databaseName`"
                else
                  {
                    db = std.array.at 1 parts,
                    role = std.array.at 0 parts,
                  })
              input.inheritedRole,
        }
      else
        {}
    )
}
