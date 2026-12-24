let command_input = import "nickelfs://command_input.json" in

{
  operation_id | not_exported = "createOrgApiKeyAccessListEntry",
  api_version | not_exported = "2023-01-01",
  input | not_exported = {
    entry | Array String | doc "Access list entries as IP addresses or CIDR blocks, e.g. `192.168.1.15`, `192.168.1.0/24`." | optional,
  },
  url_parameters = command_input.url_parameters,
  query_parameters = command_input.query_parameters,
  request =
    # The body is an array of entries. The file's request section (an array)
    # replaces the flag-derived entries wholesale, mirroring the array-body
    # precedence of replicationSpecs.
    # The body is an array of entries. A file-supplied array replaces the
    # flag-derived entries wholesale (the array-body precedence of
    # replicationSpecs); a request object - the auto-generated scalar flags
    # collected by the CLI, e.g. comment or deleteAfterDate - merges into
    # every entry instead.
    (
      if std.is_array command_input.request then
        command_input.request
      else
        std.array.map
          (fun entry =>
            (
              if std.string.contains "/" entry then
                { cidrBlock = entry }
              else if entry == "" then
                std.fail "entry must be an IP address or CIDR block, e.g. `192.168.1.15` or `192.168.1.0/24`"
              else
                { ipAddress = entry }
            )
            & command_input.request)
          (if std.record.has_field "entry" input then input.entry else [])
    ),
}
