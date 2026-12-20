mod keyring;
mod save_token;
use finanzas_ui::{config::api_url_from, shell::Shell, token::TokenSource};
use gpui_kit::{AppContext, TaskExt, WindowBounds, WindowOptions, application, px, size};
use std::sync::Arc;

use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = std::env::args_os();
    let _program = args.next();
    match (args.next(), args.next()) {
        (None, None) => {
            open_window();
            ExitCode::SUCCESS
        }
        (Some(command), None) if command == "guardar-token" => {
            let input = rpassword::prompt_password("Token: ");
            let (code, message) = save_token::run(keyring::entry().as_ref(), input);
            if code == ExitCode::SUCCESS {
                println!("{message}");
            } else {
                eprintln!("{message}");
            }
            code
        }
        _ => {
            eprintln!("Uso: akashic-desktop [guardar-token]");
            ExitCode::from(2)
        }
    }
}

fn open_window() {
    let url = api_url_from(|k| std::env::var(k).ok());
    application().run(move |cx| {
        let bounds = WindowBounds::centered(None, size(px(1280.), px(800.)), cx);
        let options = WindowOptions {
            window_bounds: Some(bounds),
            ..Default::default()
        };
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.open_window(options, move |window, cx| {
            let token: Arc<dyn TokenSource> = Arc::new(keyring::KeyringToken {
                entry: keyring::entry(),
            });
            cx.new(|cx| Shell::new(url, token, window, cx))
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
