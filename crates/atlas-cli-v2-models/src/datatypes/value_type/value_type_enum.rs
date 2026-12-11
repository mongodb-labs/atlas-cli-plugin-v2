use std::collections::BTreeSet;

use nutype::nutype;

#[nutype(
    validate(predicate = |values| !values.is_empty() && values.iter().all(|v| !v.is_empty())),
    derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)
)]
pub struct ValueTypeEnum(BTreeSet<String>);

#[cfg(test)]
mod tests {
    use maplit::btreeset;

    use super::ValueTypeEnum;

    #[test]
    fn validates() {
        assert!(ValueTypeEnum::try_new(btreeset! {"a".into(), "b".into()}).is_ok());
        assert!(ValueTypeEnum::try_new(btreeset! {}).is_err());
        assert!(ValueTypeEnum::try_new(btreeset! {"a".into(), String::new()}).is_err());
    }
}
