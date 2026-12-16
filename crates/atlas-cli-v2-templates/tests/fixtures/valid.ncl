{
  operation_id | not_exported = "createCluster",
  api_version | not_exported = "2023-02-01",
  input | not_exported = {
    groupId | String | doc "group id",
    limit | Number | doc "limit" | optional,
    count | std.number.Integer | doc "count" | default = 3,
    backup | Bool | doc "backup" | default = false,
    tags | Array String | doc "tags" | default = ["a"],
    tier | [| 'M0, 'M2, 'M5 |] | doc "tier" | default = 'M2,
  },
  url_parameters = { groupId = input.groupId },
  query_parameters = {},
  request = {},
}
