mod imap;
mod smtp;
mod tls;
use anyhow::Result;
use clap::Parser;
use rustls_pki_types::{CertificateDer, pem::PemObject};
use std::{env, fs};

#[derive(Parser)]
enum Command {
    Probe {
        #[arg(long, default_value = "INBOX")]
        mailbox: Vec<String>,
    },
    List {
        #[arg(long)]
        mailbox: String,
        #[arg(long, conflicts_with = "last")]
        since_uid: Option<u32>,
        #[arg(long)]
        last: Option<usize>,
    },
    SendPair {
        #[arg(long)]
        to: String,
        #[arg(long)]
        tag: Option<String>,
    },
}

fn required(key: &str) -> String {
    env::var(key).unwrap_or_else(|_| {
        eprintln!("falta la variable {key}");
        std::process::exit(2)
    })
}

#[tokio::main]
async fn main() -> Result<()> {
    let command = Command::parse();
    let user = required("SP001_USER");
    let file = required("SP001_PASS_FILE");
    let pem = required("SP001_CERT");
    let password = fs::read_to_string(file)?;
    let password = password.trim_end();
    let cert = CertificateDer::from_pem_file(pem)?;
    let imap = env::var("SP001_IMAP").unwrap_or_else(|_| "127.0.0.1:1143".into());
    let smtp = env::var("SP001_SMTP").unwrap_or_else(|_| "127.0.0.1:1025".into());
    let connect = || imap::connect(&imap, tls::client_config(cert.clone()), &user, password);
    match command {
        Command::Probe { mailbox } => imap::probe(connect().await?, mailbox).await,
        Command::List {
            mailbox,
            since_uid,
            last,
        } => imap::list(connect().await?, mailbox, since_uid, last).await,
        Command::SendPair { to, tag } => {
            smtp::pair(&smtp, tls::client_config(cert), &user, password, &to, tag).await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn excluye_rangos_simultaneos() {
        assert!(
            Command::try_parse_from([
                "sp001",
                "list",
                "--mailbox",
                "M",
                "--last",
                "2",
                "--since-uid",
                "3"
            ])
            .is_err()
        );
    }
}
