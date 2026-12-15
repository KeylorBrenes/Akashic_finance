pub fn api_url_from(lookup: impl Fn(&str) -> Option<String>) -> String {
    lookup("FINANZAS_API_URL")
        .or_else(|| lookup("AES_RUN_API"))
        .unwrap_or_else(|| "http://localhost:5080".into())
        .trim_end_matches('/')
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn respeta_la_precedencia_y_quita_barras() {
        assert_eq!(api_url_from(|_| None), "http://localhost:5080");
        assert_eq!(
            api_url_from(|k| (k == "AES_RUN_API").then(|| "b/".into())),
            "b"
        );
        assert_eq!(
            api_url_from(|k| Some(format!("{k}///"))),
            "FINANZAS_API_URL"
        );
    }

    proptest! {
        #[test]
        fn nunca_termina_en_barra(url in ".*/*") {
            prop_assert!(!api_url_from(|_| Some(url.clone())).ends_with('/'));
        }
    }
}
