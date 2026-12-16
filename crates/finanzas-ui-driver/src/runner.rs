use crate::file_token::FileToken;
use finanzas_ui::inicio::view::InicioView;
use finanzas_ui_driver::step::Step;
use gpui_kit::{base::test_support, test::TestWindowExt, *};
use std::{fs, time::Duration};
use std::{path::PathBuf, sync::Arc};

pub struct Runner {
    url: String,
    token: Arc<FileToken>,
    width: u32,
    timeout: u64,
    window: Option<VisualTestContext>,
}

impl Runner {
    pub fn new(url: String, width: u32, timeout: u64, path: Option<PathBuf>) -> Self {
        Self {
            token: Arc::new(FileToken { path }),
            url,
            width,
            timeout,
            window: None,
        }
    }

    pub fn run(&mut self, step: Step) -> Result<String, String> {
        use Step::*;
        if let Goto(screen) = step {
            match screen {
                "inicio" => {
                    let mut app = TestAppContext::single();
                    let window = app.add_window(|w, c| {
                        InicioView::new(self.url.clone(), self.token.clone(), w, c)
                    });
                    let cx = VisualTestContext::from_window(window.into(), &app);
                    cx.simulate_resize(size(px(self.width as f32), px(768.)));
                    self.window = Some(cx);
                }
                _ => return Err("pantalla desconocida".into()),
            }
            return Ok(String::new());
        }
        let cx = self.window.as_mut().ok_or("falta goto inicio")?;
        let mut remaining = self.timeout;
        loop {
            cx.run_until_parked();
            let texts = cx.update(visible);
            match step {
                Expect(s) | Absent(s) => {
                    if texts.iter().any(|(_, t)| t.contains(s)) == matches!(step, Expect(_)) {
                        break;
                    }
                    if remaining == 0 {
                        return Err("se agotó la espera".into());
                    }
                    let delta = remaining.min(50);
                    cx.executor().advance_clock(Duration::from_millis(delta));
                    remaining -= delta;
                    continue;
                }
                Click(s)
                    if texts
                        .iter()
                        .any(|(id, t)| *id == "retry" && (*id == s || t == s)) =>
                {
                    cx.update(|w, c| w.click("retry", c));
                }
                Wait(ms) => cx.executor().advance_clock(Duration::from_millis(ms)),
                Shot(name) => return shot(name, texts).map_err(|e| e.to_string()),
                _ => return Err("control o tecla no disponible".into()),
            }
            break;
        }
        Ok(String::new())
    }
}

fn visible(w: &mut Window, c: &mut App) -> Vec<(&'static str, String)> {
    test_support::begin_frame(w);
    w.render_frame(c);
    let mut result = Vec::new();
    for text in test_support::texts(w).iter().filter(|t| t.visible()) {
        for id in ["app-title", "api-status", "retry"] {
            if w.try_find(id)
                .is_some_and(|el| text.path().starts_with(el.path()))
            {
                result.push((id, text.text().to_string()));
            }
        }
    }
    result
}

fn shot(name: &str, texts: Vec<(&str, String)>) -> std::io::Result<String> {
    let dir = std::env::temp_dir().join("finanzas-ui-driver");
    fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{name}.txt"));
    let body: String = texts
        .into_iter()
        .map(|(id, t)| format!("{id}: {t}\n"))
        .collect();
    fs::write(&path, body)?;
    Ok(format!(" {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::{Runner, Step};
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        thread,
    };

    fn serve(listener: TcpListener) -> thread::JoinHandle<()> {
        thread::spawn(move || {
            for (path, body) in [
                ("health", r#"{"status":"ok","version":"9.9.9"}"#),
                ("session", r#"{"consumer":"escritorio"}"#),
            ] {
                let (mut stream, _) = listener.accept().unwrap();
                let mut lines = BufReader::new(&stream).lines().map(Result::unwrap);
                assert_eq!(lines.next().unwrap(), format!("GET /api/{path} HTTP/1.1"));
                assert!(lines.any(|line| line.is_empty()));
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
        })
    }

    fn token() -> tempfile::NamedTempFile {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), "abc").unwrap();
        file
    }

    #[test]
    fn muestra_la_version_real() {
        let file = token();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut runner = Runner::new(
            format!("http://{}", listener.local_addr().unwrap()),
            800,
            100,
            Some(file.path().into()),
        );
        let server = serve(listener);
        assert!(runner.run(Step::Goto("nada")).is_err());
        runner.run(Step::Goto("inicio")).unwrap();
        runner
            .run(Step::Expect("Conectado a la API · versión 9.9.9"))
            .unwrap();
        server.join().unwrap();
        assert!(runner.run(Step::Click("retry")).is_err());
    }

    #[test]
    fn reintenta_tras_un_puerto_cerrado() {
        let addr = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();
        let file = token();
        let mut runner = Runner::new(format!("http://{addr}"), 800, 100, Some(file.path().into()));
        runner.run(Step::Goto("inicio")).unwrap();
        runner.run(Step::Expect("No pude conectar")).unwrap();
        assert!(runner.run(Step::Absent("Reintentar")).is_err());
        let server = serve(TcpListener::bind(addr).unwrap());
        runner.run(Step::Click("Reintentar")).unwrap();
        runner.run(Step::Expect("Conectado")).unwrap();
        runner.run(Step::Absent("Reintentar")).unwrap();
        server.join().unwrap();
    }
}
