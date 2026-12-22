use reqwest::{blocking::Client, redirect::Policy};
use std::{sync::OnceLock, time::Duration};

static CLIENT: OnceLock<Client> = OnceLock::new();

pub(super) fn client() -> reqwest::Result<&'static Client> {
    if let Some(client) = CLIENT.get() {
        return Ok(client);
    }
    let client = Client::builder()
        .timeout(Duration::from_secs(3))
        .redirect(Policy::none())
        .build()?;
    Ok(CLIENT.get_or_init(|| client))
}

#[cfg(test)]
mod tests {
    #[test]
    fn devuelve_el_mismo_cliente() {
        assert!(std::ptr::eq(
            super::client().unwrap(),
            super::client().unwrap()
        ));
    }
}
