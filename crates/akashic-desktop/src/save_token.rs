use crate::keyring::save;
use keyring::{Entry, Error};
use std::{io, process::ExitCode};

pub fn run(entry: Result<&Entry, &Error>, input: io::Result<String>) -> (ExitCode, &'static str) {
    let Some(token) = input
        .as_deref()
        .ok()
        .map(|s| s.trim_end_matches(['\r', '\n']))
        .filter(|s| !s.is_empty())
    else {
        return (ExitCode::FAILURE, "El token está vacío; no se guardó");
    };
    if entry.is_ok_and(|entry| save(entry, token).is_ok()) {
        (
            ExitCode::SUCCESS,
            "Token guardado en el llavero del sistema",
        )
    } else {
        (
            ExitCode::FAILURE,
            "No encontré el llavero del sistema; el token no se guardó",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keyring::tests::mock;
    use proptest::prelude::*;

    #[test]
    fn entrada_invalida_no_reemplaza_el_token() {
        let entry = mock();
        entry.set_password("anterior").unwrap();
        for input in [Ok("\r\n".into()), Err(io::Error::other("lectura"))] {
            assert_eq!(
                run(Ok(&entry), input),
                (ExitCode::FAILURE, "El token está vacío; no se guardó")
            );
            assert_eq!(entry.get_password().unwrap(), "anterior");
        }
    }

    #[test]
    fn fallo_del_llavero_no_revela_el_token() {
        let entry = mock();
        let expected = (
            ExitCode::FAILURE,
            "No encontré el llavero del sistema; el token no se guardó",
        );
        assert_eq!(
            run(Err(&keyring::Error::NoEntry), Ok("privado".into())),
            expected
        );
        entry
            .get_credential()
            .downcast_ref::<keyring::mock::MockCredential>()
            .unwrap()
            .set_error(keyring::Error::NoEntry);
        assert_eq!(run(Ok(&entry), Ok("privado".into())), expected);
    }

    proptest! {
        #[test]
        fn conserva_el_token_sin_fin_de_linea(value: String) {
            let token = value.trim_end_matches(['\r','\n']);
            prop_assume!(!token.is_empty());
            let entry = mock();
            prop_assert_eq!(run(Ok(&entry), Ok(format!("{value}\r\n"))),
                (ExitCode::SUCCESS, "Token guardado en el llavero del sistema"));
            prop_assert_eq!(entry.get_password().unwrap(), token);
        }
    }
}
