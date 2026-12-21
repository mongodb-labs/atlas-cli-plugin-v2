{
  operation_id | not_exported = "updateGroupCluster",
  api_version | not_exported = "2024-10-23",
  input | not_exported = {
    groupId | String | doc "Unique 24-hexadecimal digit string that identifies your project.",
    clusterName | String | doc "Human-readable label that identifies the cluster to update.",
    mongoDBMajorVersion | String | doc "Major MongoDB version of the cluster, e.g. `8.0`. Increase by only one major version at a time." | optional,
    backupEnabled | Bool | doc "Flag that indicates whether the cluster uses Cloud Backups." | optional,
    pitEnabled | Bool | doc "Flag that indicates whether the cluster uses continuous cloud backups." | optional,
    paused | Bool | doc "Flag that indicates whether the cluster is paused. You can't update a paused cluster; set `paused` to `false` first." | optional,
    terminationProtectionEnabled | Bool | doc "Flag that indicates whether termination protection is enabled on the cluster." | optional,
  },
  url_parameters = {
    groupId = input.groupId,
    clusterName = input.clusterName,
  },
  query_parameters = {},
  request =
    {}
    & (if std.record.has_field "mongoDBMajorVersion" input then { mongoDBMajorVersion = input.mongoDBMajorVersion } else {})
    & (if std.record.has_field "backupEnabled" input then { backupEnabled = input.backupEnabled } else {})
    & (if std.record.has_field "pitEnabled" input then { pitEnabled = input.pitEnabled } else {})
    & (if std.record.has_field "paused" input then { paused = input.paused } else {})
    & (if std.record.has_field "terminationProtectionEnabled" input then { terminationProtectionEnabled = input.terminationProtectionEnabled } else {}),
}
