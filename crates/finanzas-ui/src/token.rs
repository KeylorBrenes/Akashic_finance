#[derive(Debug, PartialEq)]
pub struct TokenUnavailable;

pub trait TokenSource: Send + Sync {
    fn read(&self) -> Result<Option<String>, TokenUnavailable>;
}
