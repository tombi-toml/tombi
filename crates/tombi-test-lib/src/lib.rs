mod cache;
mod date_time;
mod logger;
mod path;
pub use cache::*;
pub use date_time::*;
pub use logger::*;
pub use path::*;

#[macro_export]
macro_rules! toml_text_assert_eq {
    ($actual:expr, $expected:expr) => {
        let expected = format!("{}\n", textwrap::dedent($expected).trim());
        pretty_assertions::assert_eq!($actual, expected);
    };
}
