use anyhow::{Context, Result, ensure};
use chrono::{DateTime, Local, SecondsFormat};
use serde_json::json;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader};

fn plain(user: &str, pass: &str) -> String {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut encoded = String::new();
    for chunk in format!("\0{user}\0{pass}").as_bytes().chunks(3) {
        let mut bytes = [0; 4];
        bytes[1..=chunk.len()].copy_from_slice(chunk);
        for i in 0..4 {
            let index = (u32::from_be_bytes(bytes) >> (18 - i * 6)) & 63;
            let symbol = alphabet[index as usize] as char;
            encoded.push(if i > chunk.len() { '=' } else { symbol });
        }
    }
    encoded
}

async fn reply(stream: &mut (impl AsyncBufRead + Unpin), code: &str) -> Result<()> {
    loop {
        let mut line = String::new();
        let size = stream.read_line(&mut line).await?;
        ensure!(size > 0, "SMTP: conexión cerrada");
        let reason = line
            .split_ascii_whitespace()
            .take_while(|s| !matches!(s.to_ascii_uppercase().as_str(), "AUTH" | "LOGIN"))
            .collect::<Vec<_>>()
            .join(" ");
        let rest = line
            .strip_prefix(code)
            .with_context(|| format!("SMTP: {reason}"))?;
        if !rest.starts_with('-') {
            let valid = rest.starts_with(' ') || rest.trim().is_empty();
            ensure!(valid, "SMTP: respuesta inválida");
            return Ok(());
        }
    }
}

async fn step<S: AsyncBufRead + AsyncWrite + Unpin>(s: &mut S, cmd: &str, ok: &str) -> Result<()> {
    s.write_all(format!("{cmd}\r\n").as_bytes()).await?;
    reply(s, ok).await
}

fn message(now: DateTime<Local>, kind: &str, tag: &str) -> (String, String, String) {
    let id = format!("<{}.{kind}@localhost>", now.format("%s%f"));
    (now.to_rfc2822(), id, format!("SP-001 {tag} {kind}"))
}

pub async fn pair(
    addr: &str,
    config: rustls::ClientConfig,
    user: &str,
    pass: &str,
    to: &str,
    tag: Option<String>,
) -> Result<()> {
    let (host, _) = addr.rsplit_once(':').context("falta puerto SMTP")?;
    let name = rustls_pki_types::ServerName::try_from(host.to_owned())?;
    let tls = tokio_rustls::TlsConnector::from(std::sync::Arc::new(config));
    let now = Local::now();
    let tag = tag.unwrap_or_else(|| now.format("%H%M%S").to_string());
    ensure!(!tag.contains(['\r', '\n']), "etiqueta inválida");
    for address in [user, to] {
        ensure!(
            !address.contains(['\r', '\n', '<', '>', ' ']) && address.contains('@'),
            "dirección inválida"
        );
    }
    let auth = plain(user, pass);
    let send = async |kind| -> Result<()> {
        let (date, id, subject) = message(now, kind, &tag);
        let mut tcp = BufReader::new(tokio::net::TcpStream::connect(addr).await?);
        reply(&mut tcp, "220").await?;
        step(&mut tcp, "EHLO localhost", "250").await?;
        step(&mut tcp, "STARTTLS", "220").await?;
        let stream = tls.connect(name.clone(), tcp.into_inner()).await?;
        let smtp = &mut BufReader::new(stream);
        step(smtp, "EHLO localhost", "250").await?;
        step(smtp, &format!("AUTH PLAIN {auth}"), "235").await?;
        step(smtp, &format!("MAIL FROM:<{user}>"), "250").await?;
        step(smtp, &format!("RCPT TO:<{to}>"), "250").await?;
        step(smtp, "DATA", "354").await?;
        let data = format!(
            "From: {user}\r\nTo: {to}\r\nDate: {date}\r\nMessage-ID: {id}\r\nSubject: {subject}\r\n\r\nPrueba de SP-001.\r\n."
        );
        step(smtp, &data, "250").await?;
        let at = Local::now().to_rfc3339_opts(SecondsFormat::Millis, false);
        println!(
            "{}",
            json!({"event":"sent","subject":subject,"message_id":id,"date":date,"at":at})
        );
        step(smtp, "QUIT", "221").await
    };
    let (cargo, iva) = tokio::join!(send("cargo"), send("IVA"));
    cargo
        .and(iva)
        .map_err(|e| redact_error(e, [&auth, pass, user, to]))
}

fn redact_error(error: anyhow::Error, secrets: [&str; 4]) -> anyhow::Error {
    let mut reason = format!("{error:#}");
    for secret in secrets {
        if !secret.is_empty() {
            reason = reason.replace(secret, "***");
        }
    }
    anyhow::anyhow!(reason)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conserva_el_motivo_con_clave_vacia() {
        let error = anyhow::anyhow!("535 denegado token");
        let result = redact_error(error, ["token", "", "u@a", "t@a"]);
        assert_eq!(result.to_string(), "535 denegado ***");
    }

    #[tokio::test]
    async fn conserva_el_rechazo_sin_exponer_auth() {
        let mut input = &b"250-local\r\n250 OK\r\n535 denegado AUTH PLAIN secreto\r\n"[..];
        reply(&mut input, "250").await.unwrap();
        let error = reply(&mut input, "235").await.unwrap_err();
        assert_eq!(error.to_string(), "SMTP: 535 denegado");
    }

    #[tokio::test]
    async fn acepta_ca_autofirmada_fijada() {
        use rcgen::{BasicConstraints, CertificateParams, IsCa, KeyPair, KeyUsagePurpose::*};
        let mut params = CertificateParams::new(vec!["127.0.0.1".into()]).unwrap();
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        params.key_usages = vec![DigitalSignature, KeyEncipherment, KeyCertSign];
        let key = KeyPair::generate().unwrap();
        let cert = params.self_signed(&key).unwrap().der().clone();
        let server = rustls::ServerConfig::builder_with_provider(
            rustls::crypto::aws_lc_rs::default_provider().into(),
        )
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert.clone()], key.serialize_der().try_into().unwrap())
        .unwrap();
        let acceptor = tokio_rustls::TlsAcceptor::from(std::sync::Arc::new(server));
        let connector =
            tokio_rustls::TlsConnector::from(std::sync::Arc::new(crate::tls::client_config(cert)));
        let (a, b) = tokio::io::duplex(8192);
        let name = "127.0.0.1".try_into().unwrap();
        let (client, peer) = tokio::join!(connector.connect(name, a), acceptor.accept(b));
        client.unwrap();
        peer.unwrap();
    }

    #[test]
    fn par_con_fecha_comun_e_identificadores_distintos() {
        let now = "2026-01-01T00:00:00Z"
            .parse::<chrono::DateTime<Local>>()
            .unwrap();
        let a = message(now, "cargo", "tag");
        let b = message(now, "IVA", "tag");
        assert_eq!(a.0, b.0);
        assert_ne!(a.1, b.1);
        assert_eq!(a.2, "SP-001 tag cargo");
        assert_eq!(plain("u", "p"), "AHUAcA==");
    }

    proptest::proptest! {
        #[test]
        fn relleno_base64(pass in "[a-z]{1,100}") {
            let encoded = plain("u", &pass);
            proptest::prop_assert_eq!(encoded.len(), 4 * (3 + pass.len()).div_ceil(3));
            proptest::prop_assert_eq!(encoded.matches('=').count(), (3 - pass.len() % 3) % 3);
        }
    }
}
