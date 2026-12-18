let command_input = import "nickelfs://command_input.json" in

{
  operation_id | not_exported = "createCluster",
  api_version | not_exported = "2023-02-01",
  input | not_exported = {
    example | String | doc "a parameter used as an example" | default = "sensible-default",
    groupId | String | doc "groupId this request is about",
    limit | Number | doc "max number of response entries" | optional,
    count | std.number.Integer | doc "number of nodes" | default = 1,
    backup | Bool | doc "enable backup" | default = false,
    tags | Array String | doc "resource tags" | default = [],
    tier | [| 'M0, 'M2, 'M5 |] | doc "cluster tier" | default = 'M2,
  },
  url_parameters = {
    groupId = input.groupId,
  },
  query_parameters =
    {} & (if std.record.has_field "limit" input then { limit = input.limit } else {}),
  request =
    command_input
    & {
      example = input.example,
      count = input.count,
      tags = input.tags,
      tier = std.string.from_enum input.tier,
    }
    & (
      if input.backup then
        {
          backupEnabled = true,
          pitEnabled = true,
        }
      else
        {}
    ),
}
