use super::on_accounts;
use crate::runner::Step;
use std::path::Path;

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
