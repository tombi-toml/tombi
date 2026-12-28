use std::path::PathBuf;

use nu_ansi_term::Style;
use tombi_diagnostic::{
    Level, Print,
    printer::{Pretty, Simple},
};

#[derive(thiserror::Error, Debug)]
pub enum Error {
    #[error(transparent)]
    Cache(#[from] tombi_cache::Error),
    #[error(transparent)]
    NotFormatted(#[from] NotFormattedError),

    #[error(transparent)]
    TombiGlob(#[from] tombi_glob::Error),

    #[error(transparent)]
    Io(#[from] std::io::Error),

    #[error("{path:?} failed to open [{source}]")]
    FileOpenFailed {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("{path:?} failed to read [{source}]")]
    FileReadFailed {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("{path:?} failed to write [{source}]")]
    FileWriteFailed {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("cannot connect to the LSP client at {address} [{source}]")]
    LspConnectFailed {
        address: String,
        #[source]
        source: std::io::Error,
    },

    #[error("stdin failed to parse")]
    StdinParseFailed,

    #[error("{0:?} failed to parse")]
    FileParseFailed(PathBuf),
}

#[derive(thiserror::Error, Debug)]
pub struct NotFormattedError {
    source_path: Option<PathBuf>,
}

impl NotFormattedError {
    #[inline]
    pub fn from_source(source_path: impl Into<PathBuf>) -> Self {
        Self {
            source_path: Some(source_path.into()),
        }
    }

    #[inline]
    pub fn from_input() -> Self {
        Self { source_path: None }
    }

    #[inline]
    pub fn into_error(self) -> Error {
        Error::NotFormatted(self)
    }
}

impl From<Option<&std::path::Path>> for NotFormattedError {
    #[inline]
    fn from(path: Option<&std::path::Path>) -> Self {
        match path {
            Some(path) => Self::from_source(path),
            None => Self::from_input(),
        }
    }
}

impl std::fmt::Display for NotFormattedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.source_path {
            Some(path) => write!(f, "{path:?} is not formatted"),
            None => write!(f, "Input is not formatted"),
        }
    }
}

impl Error {
    pub fn read_failed(path: Option<&std::path::Path>, source: std::io::Error) -> Self {
        match path {
            Some(path) => Self::FileReadFailed {
                path: path.to_owned(),
                source,
            },
            None => Self::Io(source),
        }
    }
}

impl Print<Pretty> for Error {
    fn print(&self, printer: &Pretty, writer: &mut dyn std::io::Write) -> std::io::Result<()> {
        self.print(
            &Simple {
                use_ansi_color: printer.use_ansi_color,
            },
            writer,
        )
    }
}

impl Print<Simple> for Error {
    fn print(&self, printer: &Simple, writer: &mut dyn std::io::Write) -> std::io::Result<()> {
        let message_style = if printer.use_ansi_color {
            Style::new().bold()
        } else {
            Style::new()
        };

        Level::ERROR.print(printer, writer)?;
        writeln!(writer, ": {}", message_style.paint(self.to_string()))
    }
}
