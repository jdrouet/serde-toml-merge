#![doc = include_str!("../readme.md")]
#![warn(missing_docs)]

use std::fmt;
use toml::map::Map;
use toml::Value;

/// Returned when two values at the same path have incompatible types.
#[derive(Debug, PartialEq)]
pub struct Error {
    /// Where the conflict is, like `$.foo.bar`.
    pub path: String,
    /// Type name of the value already in place.
    pub expected: &'static str,
    /// Type name of the incoming value that did not match.
    pub existing: &'static str,
}

impl Error {
    /// Builds an error from the conflict path, the existing type and the incoming type.
    pub fn new(path: String, expected: &'static str, existing: &'static str) -> Self {
        Self {
            path,
            expected,
            existing,
        }
    }
}

impl std::error::Error for Error {}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> Result<(), fmt::Error> {
        write!(
            f,
            "Incompatible types at path \"{}\", expected \"{}\" received \"{}\".",
            self.path, self.expected, self.existing
        )
    }
}

/// Merge settings. Arrays are concatenated by default, `with_replace_arrays(true)`
/// makes the incoming array replace the existing one, at any depth.
#[derive(Debug, Clone, Copy, Default)]
pub struct Merger {
    replace_arrays: bool,
}

impl Merger {
    /// Creates a `Merger` that concatenates arrays.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            replace_arrays: false,
        }
    }

    /// Whether incoming arrays replace existing ones.
    #[must_use]
    pub const fn replace_arrays(self) -> bool {
        self.replace_arrays
    }

    /// Sets whether incoming arrays replace existing ones.
    #[must_use]
    pub const fn with_replace_arrays(mut self, replace_arrays: bool) -> Self {
        self.replace_arrays = replace_arrays;
        self
    }

    /// Merges `other` into `value` and returns the result.
    pub fn merge(&self, value: Value, other: Value) -> Result<Value, Error> {
        self.merge_inner(value, other, "$")
    }

    fn merge_inner(&self, value: Value, other: Value, path: &str) -> Result<Value, Error> {
        match (value, other) {
            (Value::String(_), Value::String(inner)) => Ok(Value::String(inner)),
            (Value::Integer(_), Value::Integer(inner)) => Ok(Value::Integer(inner)),
            (Value::Float(_), Value::Float(inner)) => Ok(Value::Float(inner)),
            (Value::Boolean(_), Value::Boolean(inner)) => Ok(Value::Boolean(inner)),
            (Value::Datetime(_), Value::Datetime(inner)) => Ok(Value::Datetime(inner)),
            (Value::Array(_), Value::Array(inner)) if self.replace_arrays => {
                Ok(Value::Array(inner))
            }
            (Value::Array(mut existing), Value::Array(inner)) => {
                existing.extend(inner);
                Ok(Value::Array(existing))
            }
            (Value::Table(mut existing), Value::Table(inner)) => {
                self.merge_into_table_inner(&mut existing, inner, path)?;
                Ok(Value::Table(existing))
            }
            (v, o) => Err(Error::new(path.to_owned(), v.type_str(), o.type_str())),
        }
    }

    /// Merges `other` into `value` in place. On error `value` is left unchanged.
    pub fn merge_into_table(
        &self,
        value: &mut Map<String, Value>,
        other: Map<String, Value>,
    ) -> Result<(), Error> {
        // ponytail: clones the whole table per call so an error leaves it intact,
        // switch to a check-then-merge pass if that shows up in profiles
        let mut merged = value.clone();
        self.merge_into_table_inner(&mut merged, other, "$")?;
        *value = merged;
        Ok(())
    }

    fn merge_into_table_inner(
        &self,
        value: &mut Map<String, Value>,
        other: Map<String, Value>,
        path: &str,
    ) -> Result<(), Error> {
        for (name, inner) in other {
            if let Some(existing) = value.remove(&name) {
                let inner_path = format!("{path}.{name}");
                value.insert(name, self.merge_inner(existing, inner, &inner_path)?);
            } else {
                value.insert(name, inner);
            }
        }
        Ok(())
    }
}

/// Merges two toml tables into a single one.
pub fn merge_tables(
    mut value: Map<String, Value>,
    other: Map<String, Value>,
) -> Result<Map<String, Value>, Error> {
    Merger::new().merge_into_table_inner(&mut value, other, "$")?;
    Ok(value)
}

/// Merges `other` into `value` in place. On error `value` is left unchanged.
pub fn merge_into_table(
    value: &mut Map<String, Value>,
    other: Map<String, Value>,
) -> Result<(), Error> {
    Merger::new().merge_into_table(value, other)
}

/// Merges two toml values into a single one.
pub fn merge(value: Value, other: Value) -> Result<Value, Error> {
    Merger::new().merge(value, other)
}

#[cfg(test)]
mod tests {
    use crate::{merge, Error, Merger};

    #[test]
    fn const_merger() {
        const M: Merger = Merger::new().with_replace_arrays(true);
        assert!(M.replace_arrays());
        assert!(!Merger::default().replace_arrays());
    }

    macro_rules! should_fail {
        ($first: expr, $second: expr $(,)?) => {{
            let first = $first.parse::<toml::Table>().unwrap();
            let second = $second.parse::<toml::Table>().unwrap();
            merge(first.into(), second.into()).unwrap_err()
        }};
    }

    macro_rules! should_match {
        ($first: expr, $second: expr, $result: expr $(,)?) => {
            let first = $first.parse::<toml::Table>().unwrap();
            let second = $second.parse::<toml::Table>().unwrap();
            let result = $result.parse::<toml::Table>().unwrap();
            assert_eq!(merge(first.into(), second.into()).unwrap(), result.into());
        };
        ($first: expr, $second: expr, $result: expr, $merger: expr $(,)?) => {
            let first = $first.parse::<toml::Table>().unwrap();
            let second = $second.parse::<toml::Table>().unwrap();
            let result = $result.parse::<toml::Table>().unwrap();
            assert_eq!(
                $merger.merge(first.into(), second.into()).unwrap(),
                result.into()
            );
        };
    }
    #[test]
    fn with_basic() {
        should_match!(
            r#"string = 'foo'
integer = 42
float = 42.24
boolean = true
keep_me = true
"#,
            r#"string = 'bar'
integer = 43
float = 24.42
boolean = false
missing = true
"#,
            r#"string = 'bar'
integer = 43
float = 24.42
boolean = false
keep_me = true
missing = true
"#,
        );
    }

    #[test]
    fn with_array_merged() {
        should_match!(
            r#"foo = ["a", "b"]"#,
            r#"foo = ["c", "d"]"#,
            r#"foo = ["a", "b", "c", "d"]"#
        );
    }

    #[test]
    fn with_array_replaced() {
        should_match!(
            r#"foo = ["a", "b"]"#,
            r#"foo = ["c", "d"]"#,
            r#"foo = ["c", "d"]"#,
            Merger::new().with_replace_arrays(true)
        );
        should_match!(
            r#"foo = ["a", "b"]"#,
            r#"foo = []"#,
            r#"foo = []"#,
            Merger::new().with_replace_arrays(true)
        );
    }

    #[test]
    fn with_nested_array_replaced() {
        let mut first = "[foo]\nbar = [1, 2]".parse::<toml::Table>().unwrap();
        let second = "[foo]\nbar = [3]".parse::<toml::Table>().unwrap();
        Merger::new()
            .with_replace_arrays(true)
            .merge_into_table(&mut first, second)
            .unwrap();
        assert_eq!(first, "[foo]\nbar = [3]".parse::<toml::Table>().unwrap());
    }

    #[test]
    fn free_table_functions() {
        let first = "a = [1]\n[foo]\nbar = [1]".parse::<toml::Table>().unwrap();
        let second = "a = [2]\n[foo]\nbar = [2]".parse::<toml::Table>().unwrap();
        let expected = "a = [1, 2]\n[foo]\nbar = [1, 2]"
            .parse::<toml::Table>()
            .unwrap();
        assert_eq!(
            crate::merge_tables(first.clone(), second.clone()).unwrap(),
            expected
        );
        let mut value = first;
        crate::merge_into_table(&mut value, second).unwrap();
        assert_eq!(value, expected);
    }

    fn assert_unchanged_on_error(original: &str, other: &str, path: &str) {
        let original = original.parse::<toml::Table>().unwrap();
        let other = other.parse::<toml::Table>().unwrap();

        let mut t = original.clone();
        let err = crate::merge_into_table(&mut t, other.clone()).unwrap_err();
        assert_eq!(err.path, path);
        assert_eq!(t, original);

        let err = Merger::new().merge_into_table(&mut t, other).unwrap_err();
        assert_eq!(err.path, path);
        assert_eq!(t, original);
    }

    #[test]
    fn merge_into_table_unchanged_on_top_level_error() {
        assert_unchanged_on_error("a = 1\nb = true", "a = 2\nb = 42", "$.b");
    }

    #[test]
    fn merge_into_table_unchanged_on_nested_error() {
        assert_unchanged_on_error(
            "[foo]\nbar = \"x\"\nbaz = 1",
            "[foo]\nbar = \"y\"\nbaz = true",
            "$.foo.baz",
        );
    }

    #[test]
    fn with_table() {
        should_match!(
            r#"
            [foo]
            bar = "baz"
        "#,
            r#"
            [foo]
            hello = "world"
        "#,
            r#"
            [foo]
            bar = "baz"
            hello = "world"
        "#
        );
    }

    #[test]
    fn invalid_kinds() {
        assert_eq!(
            should_fail!("foo = true", "foo = 42"),
            Error::new("$.foo".to_owned(), "boolean", "integer")
        );
        assert_eq!(
            should_fail!("foo = \"true\"", "foo = 42.5"),
            Error::new("$.foo".to_owned(), "string", "float")
        );
    }
}
