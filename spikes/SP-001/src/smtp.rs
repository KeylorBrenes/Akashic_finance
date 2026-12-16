use anyhow::{Context, Result, anyhow};
use chrono::{DateTime, Local, SecondsFormat};
use lettre::transport::smtp::{
    authentication::Credentials,
    client::{Certificate, CertificateStore, Tls, TlsParameters},
};
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use serde_json::json;

fn message(user: &str, to: &str, tag: &str, kind: &str, now: DateTime<Local>) -> Result<Message> {
    Ok(Message::builder()
        .from(user.parse()?)
        .to(to.parse()?)
        .date(now.into())
        .message_id(None)
        .subject(format!("SP-001 {tag} {kind}"))
        .body("Prueba de SP-001.".to_owned())?)
}

pub async fn pair(
    addr: &str,
    cert: &[u8],
    user: &str,
    pass: &str,
    to: &str,
    tag: Option<String>,
) -> Result<()> {
    let (host, port) = addr.rsplit_once(':').context("falta puerto SMTP")?;
    let port = port.parse()?;
    let tls = TlsParameters::builder(host.to_owned())
        .certificate_store(CertificateStore::None)
        .add_root_certificate(Certificate::from_der(cert.to_vec())?)
        .build()?;
    let now = Local::now();
    let tag = tag.unwrap_or_else(|| now.format("%H%M%S").to_string());
    let send = async |kind| -> Result<()> {
        let mail = message(user, to, &tag, kind, now)?;
        let headers = mail.headers();
        let client = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(host)
            .port(port)
            .tls(Tls::Required(tls.clone()))
            .credentials(Credentials::new(user.into(), pass.into()))
            .build();
        client
            .send(mail.clone())
            .await
            .map_err(|_| anyhow!("falló envío SMTP de {kind}"))?;
        let at = Local::now().to_rfc3339_opts(SecondsFormat::Millis, false);
        println!(
            "{}",
            json!({"event":"sent","subject":headers.get_raw("Subject"),
            "message_id":headers.get_raw("Message-ID"),"date":headers.get_raw("Date"),"at":at})
        );
        Ok(())
    };
    let (cargo, iva) = tokio::join!(send("cargo"), send("IVA"));
    cargo.and(iva)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn par_con_fecha_comun_e_identificadores_distintos() {
        let now = "2026-01-01T00:00:00Z"
            .parse::<chrono::DateTime<Local>>()
            .unwrap();
        let build = |kind| message("a@example.org", "b@example.org", "tag", kind, now).unwrap();
        let a = build("cargo");
        let b = build("IVA");
        assert_eq!(a.headers().get_raw("Date"), b.headers().get_raw("Date"));
        assert_ne!(
            a.headers().get_raw("Message-ID"),
            b.headers().get_raw("Message-ID")
        );
        assert_eq!(a.headers().get_raw("Subject"), Some("SP-001 tag cargo"));
    }
}
