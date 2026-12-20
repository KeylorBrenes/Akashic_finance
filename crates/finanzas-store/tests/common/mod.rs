use sqlx::{Connection, PgConnection};
use std::process::Command;
use tokio::sync::Mutex;

const ROOT: &str = "postgres://finanzas:finanzas@127.0.0.1:55432";
const NAME: &str = "akashic-finanzas-acceptance-pg";

pub struct TestDb(String);

// Docker reserves a container name before the container exists, so only one test may start it.
static STARTUP: Mutex<()> = Mutex::const_new(());

async fn admin() -> Result<PgConnection, sqlx::Error> {
    PgConnection::connect(&format!("{ROOT}/postgres")).await
}

async fn start() -> PgConnection {
    let run = Command::new("docker")
        .args([
            "run",
            "-d",
            "--name",
            NAME,
            "-p",
            "127.0.0.1:55432:5432",
            "-e",
            "POSTGRES_USER=finanzas",
            "-e",
            "POSTGRES_PASSWORD=finanzas",
            "public.ecr.aws/docker/library/postgres:17-alpine",
        ])
        .status()
        .unwrap();
    if !run.success() {
        assert!(
            Command::new("docker")
                .args(["start", NAME])
                .status()
                .unwrap()
                .success()
        );
    }
    tokio::time::timeout(std::time::Duration::from_secs(30), async {
        loop {
            if let Ok(conn) = admin().await {
                break conn;
            }
        }
    })
    .await
    .expect("Postgres no responde")
}

impl TestDb {
    pub async fn new() -> Self {
        let mut conn = match admin().await {
            Ok(conn) => conn,
            Err(_) => {
                let _startup = STARTUP.lock().await;
                // Another test may have started it while this one waited.
                match admin().await {
                    Ok(conn) => conn,
                    Err(_) => start().await,
                }
            }
        };
        Self(
            sqlx::query_scalar("SELECT 'test_' || replace(gen_random_uuid()::text, '-', '')")
                .fetch_one(&mut conn)
                .await
                .unwrap(),
        )
    }

    pub fn url(&self) -> String {
        format!("{ROOT}/{}", self.0)
    }

    pub async fn create(&self) {
        sqlx::query(&format!("CREATE DATABASE {}", self.0))
            .execute(&mut admin().await.unwrap())
            .await
            .unwrap();
    }
}
