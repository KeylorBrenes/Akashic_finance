use finanzas_ui::token::{TokenSource, TokenUnavailable};
use std::{fs, io::ErrorKind, path::PathBuf};

pub(crate) struct FileToken {
    pub(crate) path: Option<PathBuf>,
}

impl TokenSource for FileToken {
    fn read(&self) -> Result<Option<String>, TokenUnavailable> {
        let Some(path) = &self.path else {
            return Ok(None);
        };
        match fs::read_to_string(path) {
            Ok(value) => {
                let token = value.trim_end_matches(['\r', '\n']);
                Ok((!token.is_empty()).then(|| token.to_owned()))
            }
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(_) => Err(TokenUnavailable),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relee_el_archivo() {
        assert_eq!(FileToken { path: None }.read(), Ok(None));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("token");
        let source = FileToken {
            path: Some(path.clone()),
        };
        assert_eq!(source.read(), Ok(None));
        fs::write(&path, " token \n").unwrap();
        assert_eq!(source.read(), Ok(Some(" token ".into())));
        fs::write(&path, "").unwrap();
        assert_eq!(source.read(), Ok(None));
        fs::write(path, [255]).unwrap();
        assert_eq!(source.read(), Err(TokenUnavailable));
    }
}
