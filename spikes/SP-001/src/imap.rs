use anyhow::{Context, Result, anyhow};
use async_imap::imap_proto::types::{AttributeValue, Response, Status};
use async_imap::{Client, Session};
use futures::TryStreamExt;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use tokio::net::TcpStream;
use tokio_rustls::{TlsConnector, client::TlsStream};

type Bridge = Session<TlsStream<TcpStream>>;

pub async fn connect(
    addr: &str,
    config: rustls::ClientConfig,
    user: &str,
    pass: &str,
) -> Result<Bridge> {
    let mut client = Client::new(TcpStream::connect(addr).await?);
    client.read_response().await?.context("sin saludo")?;
    client.run_command_and_check_ok("STARTTLS", None).await?;
    let host = addr.rsplit_once(':').context("falta puerto")?.0.to_owned();
    let stream = TlsConnector::from(std::sync::Arc::new(config))
        .connect(host.try_into()?, client.into_inner())
        .await?;
    Client::new(stream)
        .login(user, pass)
        .await
        .map_err(|(e, _)| anyhow!(e.to_string().replace(pass, "***").replace(user, "***")))
}

pub async fn probe(mut session: Bridge, boxes: Vec<String>) -> Result<()> {
    let at = chrono::Local::now().to_rfc3339();
    println!("{}", json!({"event":"connected","at":at}));
    let caps = session.capabilities().await?;
    let caps: Vec<_> = caps.iter().map(|c| format!("{c:?}")).collect();
    println!("{}", json!({"event":"capabilities","caps":caps}));
    let names: Vec<_> = session
        .list(Some(""), Some("*"))
        .await?
        .map_ok(|n| n.name().to_owned())
        .try_collect()
        .await?;
    println!("{}", json!({"event":"mailboxes","names":names}));
    for name in boxes {
        let m = session.examine(&name).await?;
        println!(
            "{}",
            json!({"event":"mailbox","name":name,"uidvalidity":m.uid_validity,
            "uidnext":m.uid_next,"exists":m.exists,"highestmodseq":m.highest_modseq})
        );
    }
    Ok(())
}

#[derive(Default, serde::Serialize)]
struct Record {
    uid: u32,
    internaldate: Option<chrono::DateTime<chrono::FixedOffset>>,
    date_header: Option<String>,
    from_domain: Option<String>,
    message_id_sha256: Option<String>,
    subject_sha256: Option<String>,
    subject_len: Option<usize>,
    size: Option<u32>,
    flags: Vec<String>,
}

fn redact_from_domain(from: &str) -> Option<String> {
    let first = from.split_once('@')?.1;
    let domain = first.split(['>', ',', ' ', '\t']).next()?;
    (!domain.is_empty() && !domain.contains('@')).then(|| domain.to_lowercase())
}

fn fingerprint(value: Option<&str>) -> Option<String> {
    value.map(|s| hex::encode(&Sha256::digest(s.trim())[..8]))
}

fn filter_since(ids: impl IntoIterator<Item = u32>, n: u32) -> Vec<u32> {
    ids.into_iter().filter(|&id| id >= n).collect()
}

fn same_second_groups(rows: &[Record]) -> Vec<Vec<u32>> {
    let mut groups = BTreeMap::<_, Vec<u32>>::new();
    for row in rows {
        if let (Some(domain), Some(date)) = (&row.from_domain, &row.internaldate) {
            let key = (domain, date.timestamp());
            groups.entry(key).or_default().push(row.uid);
        }
    }
    groups.into_values().filter(|g| g.len() > 1).collect()
}

fn record(attrs: &[AttributeValue<'_>], uid: u32) -> Result<Record> {
    let mut row = Record {
        uid,
        ..Record::default()
    };
    let mut header = None;
    for attr in attrs {
        match attr {
            AttributeValue::BodySection { data: Some(h), .. } => header = Some(h.as_ref()),
            AttributeValue::Rfc822Size(size) => row.size = Some(*size),
            AttributeValue::Flags(flags) => {
                row.flags = flags
                    .iter()
                    .map(|flag| match async_imap::types::Flag::from(flag.as_ref()) {
                        async_imap::types::Flag::Custom(s) => s.into_owned(),
                        standard => format!("\\{standard:?}"),
                    })
                    .collect();
            }
            AttributeValue::InternalDate(date) => {
                row.internaldate =
                    chrono::DateTime::parse_from_str(date, "%d-%b-%Y %H:%M:%S %z").ok();
            }
            _ => {}
        }
    }
    let raw = String::from_utf8_lossy(header.context("faltan encabezados")?)
        .replace("\r\n ", " ")
        .replace("\r\n\t", " ");
    let field = |name: &str| {
        raw.lines()
            .filter_map(|s| s.split_once(':'))
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.trim())
    };
    let subject = field("Subject");
    Ok(Record {
        date_header: field("Date").filter(|d| !d.contains('@')).map(String::from),
        from_domain: field("From").and_then(redact_from_domain),
        message_id_sha256: fingerprint(field("Message-ID")),
        subject_sha256: fingerprint(subject),
        subject_len: subject.map(str::len),
        ..row
    })
}

pub async fn list(
    mut session: Session<
        impl tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + std::fmt::Debug,
    >,
    mailbox: String,
    since: Option<u32>,
    last: Option<usize>,
) -> Result<()> {
    let m = session.examine(&mailbox).await?;
    let n = since.unwrap_or(1);
    let range = if let Some(k) = last {
        let mut ids: Vec<_> = session.uid_search("ALL").await?.into_iter().collect();
        ids.sort_unstable();
        let tail = &ids[ids.len().saturating_sub(k)..];
        tail.iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(",")
    } else {
        format!("{n}:*")
    };
    let mut rows = Vec::new();
    if !range.is_empty() {
        let query = "(UID FLAGS INTERNALDATE RFC822.SIZE BODY.PEEK[HEADER.FIELDS (DATE FROM MESSAGE-ID SUBJECT)])";
        let id = session
            .run_command(&format!("UID FETCH {range} {query}"))
            .await
            .context("UID FETCH")?;
        loop {
            let response = session
                .read_response()
                .await
                .context("UID FETCH")?
                .context("UID FETCH: conexión cerrada")?;
            let attrs = match response.parsed() {
                Response::Done {
                    tag,
                    status,
                    information,
                    ..
                } if *tag == id => {
                    anyhow::ensure!(
                        *status == Status::Ok,
                        "UID FETCH: {status:?} {}",
                        information.as_deref().unwrap_or_default()
                    );
                    break;
                }
                Response::Fetch(_, attrs) => attrs,
                _ => continue,
            };
            let uid = attrs.iter().find_map(|attr| match attr {
                AttributeValue::Uid(id) => Some(*id),
                _ => None,
            });
            if let Some(&uid) = filter_since(uid, n).first() {
                let row = record(attrs, uid)?;
                println!("{}", json!(row));
                rows.push(row);
            }
        }
    }
    println!(
        "{}",
        json!({"event":"summary","mailbox":mailbox,"uidvalidity":m.uid_validity,"count":rows.len(),"same_second":same_second_groups(&rows)})
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[tokio::test]
    async fn propaga_el_rechazo_de_uid_fetch() {
        use tokio::io::AsyncWriteExt;
        let (io, mut peer) = tokio::io::duplex(1024);
        peer.write_all(b"A0001 OK login\r\n* 0 EXISTS\r\nA0002 OK examine\r\nA0003 NO [SERVERBUG] fetch denegado\r\n")
            .await.unwrap();
        peer.shutdown().await.unwrap();
        let session = Client::new(io).login("u", "p").await.unwrap();
        let error = list(session, "INBOX".into(), Some(9), None)
            .await
            .unwrap_err();
        assert!(format!("{error:#}").contains("fetch denegado"));
    }

    #[test]
    fn conserva_solo_el_primer_dominio() {
        assert_eq!(
            redact_from_domain("Uno <a@EXAMPLE.org>, b@test.net").as_deref(),
            Some("example.org")
        );
        assert_eq!(redact_from_domain("<x@a.cr>").as_deref(), Some("a.cr"));
        assert_eq!(redact_from_domain("nadie"), None);
        assert_eq!(fingerprint(None), None);
        assert_eq!(
            fingerprint(Some(" abc ")).as_deref(),
            Some("ba7816bf8f01cfea")
        );
        assert!(filter_since([8], 9).is_empty());
    }

    #[test]
    fn limita_las_claves() {
        let json = serde_json::to_value(Record::default()).unwrap();
        assert_eq!(
            json.as_object().unwrap().keys().collect::<Vec<_>>(),
            [
                "date_header",
                "flags",
                "from_domain",
                "internaldate",
                "message_id_sha256",
                "size",
                "subject_len",
                "subject_sha256",
                "uid"
            ]
        );
    }

    proptest! {
        #[test]
        fn conserva_metadatos(uid in 1..u32::MAX, size in any::<u32>()) {
            let attrs = [
                AttributeValue::Rfc822Size(size),
                AttributeValue::Flags(vec!["\\Seen".into()]),
                AttributeValue::InternalDate("15-Dec-2026 21:28:05 -0600".into()),
                AttributeValue::BodySection {
                    section: None, index: None, data: Some(b"Subject: abc\r\n".as_slice().into()),
                },
            ];
            let row = record(&attrs, uid).unwrap();
            prop_assert_eq!((row.uid, row.size, row.subject_len), (uid, Some(size), Some(3)));
            prop_assert_eq!(row.flags, vec!["\\Seen"]);
            prop_assert_eq!(row.internaldate.unwrap().to_rfc3339(), "2026-12-15T21:28:05-06:00");
        }

        #[test]
        fn normaliza_dominio(domain in "[A-Za-z]{1,24}") {
            let from = format!("Uno <a@{domain}>, b@test.net");
            prop_assert_eq!(redact_from_domain(&from), Some(domain.to_lowercase()));
        }

        #[test]
        fn respeta_limite(ids in prop::collection::vec(any::<u32>(),0..50), n in any::<u32>()) {
            let filtered = filter_since(ids.clone(), n);
            prop_assert_eq!(filtered, ids.into_iter().filter(|id| *id >= n).collect::<Vec<_>>());
        }

        #[test]
        fn agrupa_solo_coincidencias(keys in prop::collection::vec((0..3u8,0..4u8),2..30)) {
            let rows = keys.iter().enumerate().map(|(i,(domain,second))| Record {
                uid:i as u32, from_domain:Some(domain.to_string()), internaldate:Some(format!("2026-01-01T00:00:0{second}Z").parse().unwrap()), ..Record::default()
            }).collect::<Vec<_>>();
            let groups = same_second_groups(&rows);
            for (i,key) in keys.iter().enumerate() {
                let expected = keys.iter().enumerate().filter(|(_,k)| *k==key).map(|(j,_)| j as u32).collect::<Vec<_>>();
                prop_assert_eq!(groups.iter().find(|g| g.contains(&(i as u32))), (expected.len()>1).then_some(&expected));
            }
        }
    }
}
