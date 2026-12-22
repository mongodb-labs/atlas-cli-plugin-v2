let command_input = import "nickelfs://command_input.json" in

{
  operation_id | not_exported = "updateGroupCluster",
  api_version | not_exported = "2024-10-23",
  input | not_exported = {
    provider | [| 'AWS, 'AZURE, 'GCP |] | doc "Cloud provider of the cluster's region." | default = 'AWS,
    region | String | doc "Region the cluster runs in, e.g. `US_EAST_1` (AWS), `EASTERN_US` (GCP). The update rewrites the cluster's topology to this region." | default = "US_EAST_1",
    instanceSize | [| 'M10, 'M20, 'M30, 'M40, 'M50 |] | doc "New tier for every node." | default = 'M30,
    nodeCount | std.number.Integer | doc "New number of electable nodes per shard. Atlas adds or removes nodes to match." | default = 3,
    tag | Array String | doc "Resource tags in `key=value` format, e.g. `env=prod`. Each key may only be set once. Replaces the cluster's tags." | optional,
  },
  url_parameters = command_input.url_parameters,
  query_parameters = command_input.query_parameters,
  request =
    command_input.request
    & {
      clusterType | default = "SHARDED",
      configServerManagementMode | default = "ATLAS_MANAGED",
      replicationSpecs | default = [
        {
          regionConfigs = [
            {
              providerName | default = std.string.from_enum input.provider,
              regionName | default = input.region,
              priority | default = 7,
              electableSpecs = {
                instanceSize | default = std.string.from_enum input.instanceSize,
                nodeCount | default = input.nodeCount,
              },
            },
          ],
        },
        {
          regionConfigs = [
            {
              providerName | default = std.string.from_enum input.provider,
              regionName | default = input.region,
              priority | default = 7,
              electableSpecs = {
                instanceSize | default = std.string.from_enum input.instanceSize,
                nodeCount | default = input.nodeCount,
              },
            },
          ],
        },
      ],
    }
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
