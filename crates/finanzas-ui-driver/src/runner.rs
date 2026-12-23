use crate::file_token::FileToken;
use finanzas_ui::shell::Shell;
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
                    let window = app
                        .add_window(|w, c| Shell::new(self.url.clone(), self.token.clone(), w, c));
                    let cx = VisualTestContext::from_window(window.into(), &app);
                    cx.simulate_resize(size(px(self.width as f32), px(768.)));
                    self.window = Some(cx);
                }
                "cuentas" => {
                    let cx = self.window.as_mut().ok_or("falta goto inicio")?;
                    cx.update(|w, c| press(w, c, "nav-cuentas"))?;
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
            let ready = match step {
                Expect(s) => texts.iter().any(|(_, t)| t.contains(s)),
                Absent(s) => !texts.iter().any(|(_, t)| t.contains(s)),
                Click(s) => cx
                    .update(|w, c| operate(w, c, &texts, s, None))
                    .map(|()| true)?,
                Fill(s, v) => cx
                    .update(|w, c| operate(w, c, &texts, s, Some(v)))
                    .map(|()| true)?,
                Wait(ms) => {
                    cx.executor().advance_clock(Duration::from_millis(ms));
                    true
                }
                Shot(name) => return shot(name, texts).map_err(|e| e.to_string()),
                _ => return Err("control o tecla no disponible".into()),
            };
            if ready {
                break;
            }
            if remaining == 0 {
                return Err("se agotó la espera".into());
            }
            let delta = remaining.min(50);
            cx.executor().advance_clock(Duration::from_millis(delta));
            remaining -= delta;
        }
        cx.run_until_parked();
        Ok(String::new())
    }
}

const CONTROLS: [&str; 8] = [
    "retry",
    "nav-cuentas",
    "cuentas-retry",
    "agregar-entidad",
    "guardar-entidad",
    "cancelar-entidad",
    "entidad-nombre",
    "entidad-remitentes",
];

fn visible(w: &mut Window, c: &mut App) -> Vec<(&'static str, String)> {
    test_support::begin_frame(w);
    w.render_frame(c);
    let mut result = Vec::new();
    for text in test_support::texts(w).iter().filter(|t| t.visible()) {
        let ids = ["app-title", "api-status"].into_iter().chain(CONTROLS);
        let owner = ids.into_iter().find(|id| {
            let el = w.try_find(*id);
            el.is_some_and(|el| text.path().starts_with(el.path()))
        });
        result.push((owner.unwrap_or(""), text.text().to_string()));
    }
    result
}

fn press(w: &mut Window, c: &mut App, id: &str) -> Result<(), String> {
    let control = w.try_find(id.to_owned());
    let control = control.ok_or_else(|| format!("el control {id} no está en la pantalla"))?;
    if !control.visible() {
        return Err(format!("el control {id} no está visible"));
    }
    w.click(id.to_owned(), c);
    Ok(())
}

fn operate(
    w: &mut Window,
    c: &mut App,
    texts: &[(&str, String)],
    name: &str,
    fill: Option<&str>,
) -> Result<(), String> {
    let named = |id: &&str| *id == name || texts.iter().any(|(t, s)| t == id && s == name);
    let id = CONTROLS.iter().find(|id| named(id));
    let id = id.ok_or_else(|| format!("control {name} no disponible"))?;
    press(w, c, id)?;
    if let Some(value) = fill {
        w.press("ctrl-a", c);
        w.press("backspace", c);
        for (index, line) in value.split('\n').enumerate() {
            if index > 0 {
                w.press("enter", c);
            }
            w.input(line, c);
        }
    }
    Ok(())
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
    use gpui_kit::{prelude::*, *};
    use std::{
        io::{BufRead, BufReader, Read, Write},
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
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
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
    fn reintenta_tras_un_corte_de_conexion() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let disconnect = thread::spawn(move || {
            drop(listener.accept().unwrap());
            listener
        });
        let file = token();
        let mut runner = Runner::new(format!("http://{addr}"), 800, 100, Some(file.path().into()));
        runner.run(Step::Goto("inicio")).unwrap();
        runner.run(Step::Expect("No pude conectar")).unwrap();
        assert!(runner.run(Step::Absent("Reintentar")).is_err());
        let server = serve(disconnect.join().unwrap());
        runner.run(Step::Click("Reintentar")).unwrap();
        runner.run(Step::Expect("Conectado")).unwrap();
        runner.run(Step::Absent("Reintentar")).unwrap();
        server.join().unwrap();
    }

    const ENTITIES: &str = r#"[{"id":"1","name":"Banco Uno","senders":["uno@x.y"]}]"#;
    const INVALID: &str = r#"{"type":"x/invalid-entity","title":"t","status":422,
"detail":"Agregá al menos un remitente."}"#;
    const CREATED: &str = r#"{"id":"2","name":"Banco Dos","senders":["a@x.y","b@x.y"]}"#;

    fn serve_entities(
        listener: TcpListener,
        writes: Vec<(&'static str, u16, &'static str)>,
    ) -> thread::JoinHandle<Vec<String>> {
        thread::spawn(move || {
            let mut bodies = Vec::new();
            for (line, code, body) in [
                (
                    "GET /api/health",
                    200,
                    r#"{"status":"ok","version":"9.9.9"}"#,
                ),
                ("GET /api/session", 200, r#"{"consumer":"escritorio"}"#),
                ("GET /api/entities", 200, ENTITIES),
            ]
            .into_iter()
            .chain(writes)
            {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(&stream);
                let mut request = String::new();
                reader.read_line(&mut request).unwrap();
                assert!(request.starts_with(line), "{request}");
                let mut length = 0;
                for header in reader.by_ref().lines().map(Result::unwrap) {
                    if header.is_empty() {
                        break;
                    }
                    if let Some(value) = header.to_lowercase().strip_prefix("content-length: ") {
                        length = value.parse().unwrap();
                    }
                }
                let mut sent = vec![0; length];
                reader.read_exact(&mut sent).unwrap();
                bodies.push(String::from_utf8(sent).unwrap());
                let reply = format!(
                    "HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                stream.write_all(reply.as_bytes()).unwrap();
            }
            bodies
        })
    }

    #[test]
    fn da_de_alta_una_entidad_con_los_controles_de_la_vista_real() {
        let file = token();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let mut runner = Runner::new(url, 1000, 2000, Some(file.path().into()));
        let writes = vec![
            ("POST /api/entities", 422, INVALID),
            ("POST /api/entities", 201, CREATED),
        ];
        let server = serve_entities(listener, writes);
        runner.run(Step::Goto("inicio")).unwrap();
        runner.run(Step::Expect("Conectado")).unwrap();
        runner.run(Step::Goto("cuentas")).unwrap();
        runner.run(Step::Click("agregar-entidad")).unwrap();
        runner.run(Step::Expect("Nueva entidad")).unwrap();
        assert!(runner.run(Step::Fill("otro", "x")).is_err());
        runner
            .run(Step::Fill("entidad-nombre", "Banco Dos"))
            .unwrap();
        runner.run(Step::Fill("entidad-remitentes", "  ")).unwrap();
        runner.run(Step::Click("Guardar")).unwrap();
        runner
            .run(Step::Expect("Agregá al menos un remitente."))
            .unwrap();
        runner.run(Step::Expect("Cancelar")).unwrap();
        runner
            .run(Step::Fill("entidad-remitentes", "a@x.y\n\nb@x.y"))
            .unwrap();
        runner.run(Step::Click("guardar-entidad")).unwrap();
        runner
            .run(Step::Expect("Entidad registrada: Banco Dos"))
            .unwrap();
        runner.run(Step::Expect("b@x.y")).unwrap();
        runner.run(Step::Expect("uno@x.y")).unwrap();
        runner.run(Step::Absent("Cancelar")).unwrap();
        let bodies = server.join().unwrap();
        assert_eq!(bodies[3], r#"{"name":"Banco Dos","senders":[]}"#);
        assert_eq!(
            bodies[4],
            r#"{"name":"Banco Dos","senders":["a@x.y","b@x.y"]}"#
        );
    }

    fn on_accounts(
        width: u32,
    ) -> (
        Runner,
        thread::JoinHandle<Vec<String>>,
        tempfile::NamedTempFile,
    ) {
        let file = token();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let mut runner = Runner::new(url, width, 2000, Some(file.path().into()));
        let server = serve_entities(listener, vec![]);
        runner.run(Step::Goto("inicio")).unwrap();
        runner.run(Step::Expect("Conectado")).unwrap();
        (runner, server, file)
    }

    #[test]
    fn el_alta_cabe_en_anchos_estrechos() {
        for width in [640, 850] {
            let (mut runner, server, _file) = on_accounts(width);
            runner.run(Step::Goto("cuentas")).unwrap();
            runner.run(Step::Click("agregar-entidad")).unwrap();
            runner.run(Step::Fill("entidad-nombre", "Banco")).unwrap();
            runner.run(Step::Expect("Nueva entidad")).unwrap();
            runner.run(Step::Click("cancelar-entidad")).unwrap();
            runner.run(Step::Expect("Agregar entidad")).unwrap();
            server.join().unwrap();
        }
    }

    #[test]
    fn un_control_ausente_o_fuera_de_vista_falla_de_inmediato() {
        let (mut runner, server, _file) = on_accounts(800);
        let missing = runner.run(Step::Click("agregar-entidad"));
        assert_eq!(
            missing,
            Err("el control agregar-entidad no está en la pantalla".into())
        );
        runner.run(Step::Goto("cuentas")).unwrap();
        runner.run(Step::Expect("Banco Uno")).unwrap();
        server.join().unwrap();

        struct HiddenControl(FocusHandle);
        impl Render for HiddenControl {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div().size_full().overflow_hidden().child(
                    div()
                        .id("agregar-entidad")
                        .test_support()
                        .track_focus(&self.0)
                        .absolute()
                        .left(px(200.))
                        .size(px(40.)),
                )
            }
        }
        let mut app = TestAppContext::single();
        let window = app.add_window(|_, cx| HiddenControl(cx.focus_handle()));
        let cx = VisualTestContext::from_window(window.into(), &app);
        cx.simulate_resize(size(px(100.), px(100.)));
        runner.window = Some(cx);
        let hidden = runner.run(Step::Click("agregar-entidad"));
        assert_eq!(
            hidden,
            Err("el control agregar-entidad no está visible".into())
        );
    }
}
