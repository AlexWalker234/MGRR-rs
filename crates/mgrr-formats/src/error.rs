use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("bad magic: expected {expected:?}, found {found:?}")]
    BadMagic { expected: &'static str, found: Vec<u8> },
    #[error("unexpected end of data at offset {0:#x}")]
    Eof(usize),
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn slice(data: &[u8], off: usize, len: usize) -> Result<&[u8]> {
    data.get(off..off.checked_add(len).ok_or(Error::Eof(off))?)
        .ok_or(Error::Eof(off))
}

pub(crate) fn check_magic(data: &[u8], magic: &'static [u8], name: &'static str) -> Result<()> {
    if data.len() < magic.len() || &data[..magic.len()] != magic {
        return Err(Error::BadMagic {
            expected: name,
            found: data.iter().take(magic.len()).copied().collect(),
        });
    }
    Ok(())
}
