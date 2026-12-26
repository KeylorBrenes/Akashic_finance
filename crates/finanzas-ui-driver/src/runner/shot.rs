use crate::window::HeadlessWindow;
use gpui_kit::Window;
use std::{fs, io::ErrorKind};

pub(super) fn shot(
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
