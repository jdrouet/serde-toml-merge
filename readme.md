# Serde Toml Merge

[![codecov](https://codecov.io/gh/jdrouet/serde-toml-merge/branch/main/graph/badge.svg?token=VR6M1YHRFA)](https://codecov.io/gh/jdrouet/serde-toml-merge)

Just like [serde_merge](https://crates.io/crates/serde_merge), this crate allows you to merge [`toml`](https://crates.io/crates/toml) values.

## How to use

```rust
use serde_toml_merge::merge;
use toml::Table;

fn main() {
    let first = r#"
string = "foo"
integer = 42
float = 42.24
boolean = true
keep_me = true
"#
    .parse::<Table>()
    .unwrap();

    let second = r#"
string = "bar"
integer = 43
float = 24.42
boolean = false
missing = true
"#
    .parse::<Table>()
    .unwrap();

    let expected = r#"
string = "bar"
integer = 43
float = 24.42
boolean = false
keep_me = true
missing = true
"#
    .parse::<Table>()
    .unwrap();

    assert_eq!(merge(first.into(), second.into()).unwrap(), expected.into());
}
```

### Replacing arrays

By default arrays are concatenated. Use a `Merger` to make the incoming array replace the existing one.

```rust
use serde_toml_merge::Merger;
use toml::Table;

fn main() {
    let first = r#"foo = ["a"]"#.parse::<Table>().unwrap();
    let second = r#"foo = ["b"]"#.parse::<Table>().unwrap();
    let expected = r#"foo = ["b"]"#.parse::<Table>().unwrap();

    let merger = Merger::new().with_replace_arrays(true);
    assert_eq!(
        merger.merge(first.into(), second.into()).unwrap(),
        expected.into()
    );
}
```
