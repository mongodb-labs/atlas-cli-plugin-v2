let template = import "nickelfs://template.ncl" in
let provided = import "nickelfs://input.json" in
let enum_fields = import "nickelfs://enum_fields.json" in
let provided = std.record.map (fun name value =>
  if std.array.elem name enum_fields then
    value | std.enum.TagOrString
  else
    value
) provided in
let configured = template & { input = template.input & provided } in
{
  url_parameters = configured.url_parameters,
  query_parameters = configured.query_parameters,
  request = configured.request,
}
