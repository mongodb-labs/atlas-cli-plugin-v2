let command_input = import "nickelfs://command_input.json" in

{
  operation_id | not_exported = "updateGroupClusterBackupSchedule",
  api_version | not_exported = "2024-08-05",
  input | not_exported = {
    policy | Array String | doc "Backup policy item in `frequencyType:frequencyInterval:retentionUnit:retentionValue` format, e.g. `daily:1:days:7`. Replaces the schedule's policy." | optional,
  },
  url_parameters = command_input.url_parameters,
  query_parameters = command_input.query_parameters,
  request =
    command_input.request
    & (
      if std.record.has_field "policy" input then
        {
          policies | default = [
            {
              policy =
                std.array.map
                  (fun item =>
                    let parts = std.string.split ":" item in
                    if std.array.length parts != 4
                       || std.array.at 0 parts == ""
                       || std.array.at 1 parts == ""
                       || std.array.at 2 parts == ""
                       || std.array.at 3 parts == "" then
                      std.fail
                        "policy item `%{item}` must be in `frequencyType:frequencyInterval:retentionUnit:retentionValue` format, e.g. `daily:1:days:7`"
                    else
                      {
                        frequencyType = std.array.at 0 parts,
                        frequencyInterval = std.string.to_number (std.array.at 1 parts),
                        retentionUnit = std.array.at 2 parts,
                        retentionValue = std.string.to_number (std.array.at 3 parts),
                      })
                  input.policy,
            },
          ],
        }
      else
        {}
    ),
}
