{
  operation_id | not_exported = "createGroupClusterIndexRollingIndex",
  api_version | not_exported = "2023-01-01",
  input | not_exported = {
    groupId | String | doc "Unique 24-hexadecimal digit string that identifies the project.",
    clusterName | String | doc "Human-readable label that identifies the cluster.",
    db | String | doc "Human-readable label of the database that holds the collection.",
    collection | String | doc "Human-readable label of the collection for the index.",
    keys | Array String | doc "Index keys in `field:type` format, e.g. `property_type:1`.",
    name | String | doc "Human-readable label that identifies the index." | optional,
    sparse | Bool | doc "Create a sparse index." | default = false,
  },
  url_parameters = {
    groupId = input.groupId,
    clusterName = input.clusterName,
  },
  query_parameters = {},
  request = {
    db = input.db,
    collection = input.collection,
    keys = std.array.map
      (fun key =>
        let parts = std.string.split ":" key in
        std.record.insert (std.array.first parts) (std.array.last parts) {}
      )
      input.keys,
    options = { sparse = input.sparse } & (
      if std.record.has_field "name" input then { name = input.name } else {}
    ),
  },
}
