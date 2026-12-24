use crate::{file_token::FileToken, window::HeadlessWindow};
use finanzas_ui::shell;
use finanzas_ui_driver::step::Step;
use gpui_kit::{base::test_support, test::TestWindowExt, *};
use std::{fs, io::ErrorKind, time::Duration};
use std::{path::PathBuf, sync::Arc};

pub struct Runner {
    url: String,
    token: Arc<FileToken>,
    width: u32,
    timeout: u64,
    window: Option<HeadlessWindow>,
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
                    let size = size(px(self.width as f32), px(800.));
                    let (url, token) = (self.url.clone(), self.token.clone());
                    let window = HeadlessWindow::open(size, |w, c| shell::root(url, token, w, c))?;
                    self.window = Some(window);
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
                Click(s) => cx.update(|w, c| operate(w, c, s, None)).map(|()| true)?,
                Fill(s, v) => cx.update(|w, c| operate(w, c, s, Some(v))).map(|()| true)?,
                Select(id, text) => cx.update(|w, c| select(w, c, id, text)).map(|()| true)?,
                Press(
                    key @ ("tab" | "shift-tab" | "enter" | "space" | "escape" | "up" | "down"),
                ) => {
                    cx.update(|w, c| w.press(key, c));
                    true
                }
                Wait(ms) => {
                    cx.advance_clock(Duration::from_millis(ms));
                    true
                }
                Shot(name) => return shot(cx, name, texts),
                _ => return Err("control o tecla no disponible".into()),
            };
            if ready {
                break;
            }
            if remaining == 0 {
                return Err("se agotó la espera".into());
            }
            let delta = remaining.min(50);
            cx.advance_clock(Duration::from_millis(delta));
            remaining -= delta;
        }
        cx.run_until_parked();
        Ok(String::new())
    }
}

fn visible(w: &mut Window, c: &mut App) -> Vec<(String, String)> {
    test_support::begin_frame(w);
    w.render_frame(c);
    let elements = test_support::snapshots(w);
    let mut result = Vec::new();
    for text in test_support::texts(w).iter().filter(|t| t.visible()) {
        let owner = elements
            .iter()
            .filter(|el| text.path().starts_with(el.path()))
            .filter_map(|el| match el.path().last() {
                Some(ElementId::Name(id)) => Some((el.path().len(), id)),
                _ => None,
            })
            .max_by_key(|(depth, _)| *depth);
        let id = owner.map_or_else(String::new, |(_, id)| id.to_string());
        result.push((id, text.text().to_string()));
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

/// Opens the list `id` and picks its first option that shows exactly `text`.
fn select(w: &mut Window, c: &mut App, id: &str, text: &str) -> Result<(), String> {
    press(w, c, id)?;
    test_support::begin_frame(w);
    w.render_frame(c);
    let elements = test_support::snapshots(w);
    let name = ElementId::Name(id.to_owned().into());
    let control = elements.iter().find(|el| el.path().last() == Some(&name));
    let path = control.map_or(&[][..], |el| el.path());
    let inside = elements.iter().filter(|el| el.path().starts_with(path));
    let with_role = |role| inside.clone().filter(move |el| el.role() == Some(role));
    let mut options: Vec<_> = with_role(Role::ListBoxOption).collect();
    options.sort_by_key(|option| option.bounds().origin.y);
    let texts = test_support::texts(w);
    let shows = |path| {
        texts
            .iter()
            .any(|t| t.text() == text && t.path().starts_with(path))
    };
    let Some(index) = options.iter().position(|option| shows(option.path())) else {
        w.press("escape", c);
        return Err(format!("la opción «{text}» no está en la lista {id}"));
    };
    let center = options[index].bounds().center();
    let window = Bounds::new(Point::default(), w.viewport_size());
    let in_view = window.contains(&center)
        && with_role(Role::ListBox).any(|list| list.bounds().contains(&center));
    match options[index].path().last() {
        Some(option) if in_view => w.within(id.to_owned()).click(option.clone(), c),
        // Out of view there is nothing to click: walk to it with the arrows.
        _ => {
            let ups = std::iter::repeat_n("up", options.len());
            let downs = std::iter::repeat_n("down", index);
            for key in ups.chain(downs).chain(["enter"]) {
                w.press(key, c);
            }
        }
    }
    Ok(())
}

fn operate(w: &mut Window, c: &mut App, name: &str, fill: Option<&str>) -> Result<(), String> {
    let elements = test_support::snapshots(w);
    let mut controls = elements.iter().filter_map(|el| match el.path().last() {
        Some(ElementId::Name(id)) => Some((el, id.as_ref())),
        _ => None,
    });
    let id = controls
        .clone()
        .find(|(el, id)| *id == name && el.focused().is_some())
        .or_else(|| {
            let texts = test_support::texts(w);
            controls.find(|(el, _)| {
                texts.iter().any(|text| {
                    text.visible() && text.text() == name && text.path().starts_with(el.path())
                }) && el.focused().is_some()
            })
        })
        .map(|(_, id)| id)
        .ok_or_else(|| format!("el control {name} no está en la pantalla"))?;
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

fn shot(
    window: &mut HeadlessWindow,
    name: &str,
    texts: Vec<(String, String)>,
) -> Result<String, String> {
    let dir = std::env::temp_dir().join("finanzas-ui-driver");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{name}.png"));
    match fs::remove_file(&path) {
        Err(e) if e.kind() != ErrorKind::NotFound => return Err(e.to_string()),
        _ => {}
    }
    let body: String = texts
        .into_iter()
        .map(|(id, t)| format!("{id}: {t}\n"))
        .collect();
    fs::write(dir.join(format!("{name}.txt")), body).map_err(|e| e.to_string())?;
    let image = window.capture(Window::render_to_image)?;
    image.save(&path).map_err(|e| e.to_string())?;
    Ok(format!(" {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::{HeadlessWindow, Runner, Step};
    use gpui_kit::AnyElement;
    use gpui_kit::{
        Context, Entity, FocusHandle, InteractiveElement, IntoElement, ParentElement, Render, Role,
        StatefulInteractiveElement, Styled, TestSupportExt, Window,
        base::{
            Select, TestTextExt,
            actions::{SelectDown, SelectUp},
        },
        div,
        prelude::FluentBuilder,
        px, size,
    };
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
        path::Path,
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
                ("GET /api/accounts", 200, "[]"),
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
        let mut runner = Runner::new(url, 1280, 2000, Some(file.path().into()));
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
        assert_eq!(bodies[4], r#"{"name":"Banco Dos","senders":[]}"#);
        assert_eq!(
            bodies[5],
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
    fn pulsa_las_teclas_admitidas_y_rechaza_otras() {
        let (mut runner, server, _file) = on_accounts(800);
        assert_eq!(
            runner.run(Step::Press("ctrl-")),
            Err("control o tecla no disponible".into())
        );
        for key in ["tab", "space", "escape", "shift-tab", "enter"] {
            runner.run(Step::Press(key)).unwrap();
        }
        runner.run(Step::Expect("Banco Uno")).unwrap();
        server.join().unwrap();
    }

    #[test]
    fn vuelve_a_inicio_por_id_y_por_texto() {
        for control in ["nav-inicio", "Inicio"] {
            let (mut runner, server, _file) = on_accounts(800);
            runner.run(Step::Goto("cuentas")).unwrap();
            runner.run(Step::Expect("Banco Uno")).unwrap();
            server.join().unwrap();
            runner.run(Step::Click(control)).unwrap();
            runner.run(Step::Expect("Akashic · Finanzas")).unwrap();
        }
    }

    #[test]
    fn el_estado_no_es_un_control_y_la_captura_conserva_su_id() {
        let (mut runner, server, file) = on_accounts(800);
        let name = file.path().file_name().unwrap().to_str().unwrap();
        let shot = runner.run(Step::Shot(name)).unwrap();
        let image = Path::new(shot.strip_prefix(' ').unwrap());
        assert!(shot.ends_with(&format!("{name}.png")), "{shot}");
        let texts = image.with_file_name(format!("{name}.txt"));
        let body = std::fs::read_to_string(&texts).unwrap();
        std::fs::remove_file(image).unwrap();
        std::fs::remove_file(texts).unwrap();
        assert!(body.contains("app-title: Akashic · Finanzas\n"), "{body}");
        assert!(body.contains("api-status: Conectado a la API"), "{body}");
        assert_eq!(
            runner.run(Step::Click("api-status")),
            Err("el control api-status no está en la pantalla".into())
        );
        runner.run(Step::Goto("cuentas")).unwrap();
        runner.run(Step::Expect("Banco Uno")).unwrap();
        server.join().unwrap();
    }

    #[test]
    fn una_captura_imposible_falla_y_borra_la_anterior() {
        let (mut runner, server, file) = on_accounts(800);
        let name = file.path().file_name().unwrap().to_str().unwrap();
        let shot = runner.run(Step::Shot(name)).unwrap();
        let image = Path::new(shot.strip_prefix(' ').unwrap());
        assert!(image.exists());
        runner.run(Step::Goto("cuentas")).unwrap();
        runner.run(Step::Expect("Banco Uno")).unwrap();
        server.join().unwrap();
        runner.width = 1_000_000;
        runner.run(Step::Goto("inicio")).unwrap();
        let error = runner.run(Step::Shot(name)).unwrap_err();
        assert!(
            error.starts_with("no se pudo dibujar la ventana: "),
            "{error}"
        );
        assert!(!image.exists());
        std::fs::remove_file(image.with_file_name(format!("{name}.txt"))).unwrap();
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

    /// A minimal list to pick from, with the roles and ids the step relies on.
    struct Picker {
        open: bool,
        cursor: usize,
        chosen: Option<usize>,
        focus: FocusHandle,
    }

    impl Picker {
        fn set_open(&mut self, open: bool) {
            self.open = open;
            self.cursor = self.chosen.unwrap_or(0);
        }

        fn pick(&mut self, index: usize, cx: &mut Context<Self>) {
            self.chosen = Some(index);
            self.open = false;
            cx.notify();
        }

        fn option(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
            let name = format!("Opción {index}");
            let detail = format!("a{index}@x.y, b{index}@x.y");
            let option = div().id(("option", index)).test_support();
            let option = option.role(Role::ListBoxOption).flex_none().h(px(50.));
            option
                .on_click(cx.listener(move |p, _, _, cx| p.pick(index, cx)))
                .child(name.clone().test_text(name))
                .child(detail.clone().test_text(detail))
                .into_any_element()
        }
    }

    impl Render for Picker {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let (this, confirm) = (cx.entity(), cx.entity());
            let options: Vec<_> = (0..30).map(|i| self.option(i, cx)).collect();
            let list = div().id("options").test_support().role(Role::ListBox);
            let list = list.overflow_y_scroll().max_h(px(120.)).flex().flex_col();
            let select = Select::new("lista")
                .open(self.open)
                .focus_handle(&self.focus)
                .on_open_change(move |open, _, cx| this.update(cx, |p, _| p.set_open(open)))
                .on_confirm(move |_, cx| confirm.update(cx, |p, cx| p.pick(p.cursor, cx)))
                .child(
                    div()
                        .id("field")
                        .h(px(40.))
                        .on_click(cx.listener(|p, _, w, c| {
                            p.focus.focus(w, c);
                            p.set_open(!p.open);
                            c.notify();
                        })),
                )
                .when(self.open, |select| select.child(list.children(options)));
            let up = cx.listener(|p, _: &SelectUp, _, _| p.cursor = p.cursor.saturating_sub(1));
            let down = cx.listener(|p, _: &SelectDown, _, _| {
                p.cursor = if p.open { (p.cursor + 1).min(29) } else { 0 };
            });
            div()
                .size_full()
                .on_action(up)
                .on_action(down)
                .child(select)
        }
    }

    fn picker() -> (Runner, Entity<Picker>) {
        let mut picker = None;
        let window = HeadlessWindow::open(size(px(400.), px(800.)), |_, cx| {
            gpui_kit::init(cx);
            picker = Some(cx.entity());
            Picker {
                open: false,
                cursor: 0,
                chosen: None,
                focus: cx.focus_handle(),
            }
        });
        let mut runner = Runner::new(String::new(), 400, 100, None);
        runner.window = Some(window.unwrap());
        (runner, picker.unwrap())
    }

    fn chosen(runner: &mut Runner, picker: &Entity<Picker>) -> Option<usize> {
        let cx = runner.window.as_mut().unwrap();
        cx.update(|_, c| picker.read(c).chosen)
    }

    #[test]
    fn elige_por_nombre_por_detalle_y_fuera_de_la_zona_visible() {
        let (mut runner, picker) = picker();
        for (text, index) in [
            ("Opción 2", 2),
            ("a4@x.y, b4@x.y", 4),
            ("Opción 27", 27),
            ("Opción 0", 0),
        ] {
            runner.run(Step::Select("lista", text)).unwrap();
            assert_eq!(chosen(&mut runner, &picker), Some(index));
            runner.run(Step::Absent("Opción 1")).unwrap();
        }
    }

    #[test]
    fn un_control_o_una_opcion_ausentes_fallan_y_la_lista_queda_cerrada() {
        let (mut runner, picker) = picker();
        assert_eq!(
            runner.run(Step::Select("otra", "Opción 2")),
            Err("el control otra no está en la pantalla".into())
        );
        for text in ["Opción 99", "Opción"] {
            assert_eq!(
                runner.run(Step::Select("lista", text)),
                Err(format!("la opción «{text}» no está en la lista lista"))
            );
            runner.run(Step::Absent("Opción 1")).unwrap();
        }
        assert_eq!(chosen(&mut runner, &picker), None);
    }

    #[test]
    fn las_flechas_recorren_la_lista_abierta() {
        let (mut runner, picker) = picker();
        runner.run(Step::Click("lista")).unwrap();
        for key in ["down", "down", "up", "enter"] {
            runner.run(Step::Press(key)).unwrap();
        }
        assert_eq!(chosen(&mut runner, &picker), Some(1));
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
        let window = HeadlessWindow::open(size(px(100.), px(100.)), |_, cx| {
            HiddenControl(cx.focus_handle())
        });
        runner.window = Some(window.unwrap());
        let hidden = runner.run(Step::Click("agregar-entidad"));
        assert_eq!(
            hidden,
            Err("el control agregar-entidad no está visible".into())
        );
    }
}
