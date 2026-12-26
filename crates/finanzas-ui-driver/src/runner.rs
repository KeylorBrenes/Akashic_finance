mod controls;
mod shot;

use crate::{file_token::FileToken, window::HeadlessWindow};
use controls::{operate, press, select, visible};
use finanzas_ui::shell;
use finanzas_ui_driver::step::Step;
use gpui_kit::{test::TestWindowExt, *};
use shot::shot;
use std::time::Duration;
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
                    key @ ("tab" | "shift-tab" | "enter" | "space" | "escape" | "up" | "down"
                    | "left" | "right" | "pageup" | "pagedown" | "home" | "end"),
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

#[cfg(test)]
mod tests;
