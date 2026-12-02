use std::collections::BTreeSet;
use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

use serde::de::value::MapAccessDeserializer;
use serde::de::{self, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::operation_id::OperationId;

/// An operation slot: the spec operation and the templates that apply to it.
///
/// In YAML this is either a bare operation id (`read: getGroupCluster`) or an
/// object (`operationId: ...`, `templates: [...]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationConfig {
    pub operation_id: OperationId,
    pub template: BTreeSet<PathBuf>,
}

impl From<OperationId> for OperationConfig {
    fn from(operation_id: OperationId) -> Self {
        Self {
            operation_id,
            template: BTreeSet::new(),
        }
    }
}

impl<'de> Deserialize<'de> for OperationConfig {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(OperationConfigVisitor)
    }
}

/// Writes the short form (the bare operation id) when there are no templates.
impl Serialize for OperationConfig {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.template.is_empty() {
            self.operation_id.serialize(serializer)
        } else {
            OperationConfigObject {
                operation_id: self.operation_id.clone(),
                template: self.template.clone(),
            }
            .serialize(serializer)
        }
    }
}

/// The object form of an [`OperationConfig`], which is what the YAML keys map to.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OperationConfigObject {
    #[serde(rename = "operationId")]
    operation_id: OperationId,
    #[serde(default, rename = "templates")]
    template: BTreeSet<PathBuf>,
}

struct OperationConfigVisitor;

impl<'de> Visitor<'de> for OperationConfigVisitor {
    type Value = OperationConfig;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an operation id string or an object with `operationId` and `templates`")
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
        OperationId::from_str(value)
            .map(OperationConfig::from)
            .map_err(E::custom)
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
        let object = OperationConfigObject::deserialize(MapAccessDeserializer::new(map))?;
        Ok(OperationConfig {
            operation_id: object.operation_id,
            template: object.template,
        })
    }
}

#[cfg(test)]
mod tests {
    use maplit::btreeset;

    use super::*;

    #[test]
    fn from_string_has_no_templates() {
        let yaml = include_str!("../../tests/fixtures/operation_config/string.yaml");
        let config: OperationConfig = serde_saphyr::from_str(yaml).unwrap();
        assert_eq!(
            config,
            OperationConfig {
                operation_id: "getGroupCluster".parse().unwrap(),
                template: btreeset! {}
            }
        );
    }

    #[test]
    fn from_object_sorts_and_dedups_templates() {
        let yaml = include_str!("../../tests/fixtures/operation_config/object.yaml");
        let config: OperationConfig = serde_saphyr::from_str(yaml).unwrap();
        assert_eq!(
            config,
            OperationConfig {
                operation_id: "createGroupCluster".parse().unwrap(),
                template: btreeset! {"./a.ncl".into(), "./b.ncl".into()}
            }
        );
    }

    #[test]
    fn from_object_without_templates() {
        let yaml =
            include_str!("../../tests/fixtures/operation_config/object_without_templates.yaml");
        let config: OperationConfig = serde_saphyr::from_str(yaml).unwrap();
        assert_eq!(
            config,
            OperationConfig {
                operation_id: "getGroupCluster".parse().unwrap(),
                template: btreeset! {}
            }
        );
    }

    #[test]
    fn invalid_input_is_rejected() {
        for (name, yaml) in [
            (
                "invalid_operation_id",
                include_str!("../../tests/fixtures/invalid/invalid_operation_id.yaml"),
            ),
            (
                "missing_operation_id",
                include_str!("../../tests/fixtures/invalid/missing_operation_id.yaml"),
            ),
            (
                "unknown_field",
                include_str!("../../tests/fixtures/invalid/unknown_field.yaml"),
            ),
            (
                "sequence",
                include_str!("../../tests/fixtures/invalid/sequence.yaml"),
            ),
        ] {
            assert!(
                serde_saphyr::from_str::<OperationConfig>(yaml).is_err(),
                "{name}"
            );
        }
    }

    #[test]
    fn serializes_short_form_without_templates() {
        let yaml = serde_saphyr::to_string(&OperationConfig {
            operation_id: "getGroupCluster".parse().unwrap(),
            template: btreeset! {},
        })
        .unwrap();
        assert_eq!(
            yaml.trim_end(),
            include_str!("../../tests/fixtures/operation_config/string.yaml").trim_end()
        );
    }

    #[test]
    fn round_trips_with_templates() {
        let yaml = include_str!("../../tests/fixtures/operation_config/object.yaml");
        let config: OperationConfig = serde_saphyr::from_str(yaml).unwrap();
        let yaml = serde_saphyr::to_string(&config).unwrap();
        assert_eq!(
            serde_saphyr::from_str::<OperationConfig>(&yaml).unwrap(),
            config
        );
    }
}
