pub mod token;
pub(crate) mod api {
    mod client;
    pub(crate) mod entities;
    pub(crate) mod health;
    pub(crate) mod session;
}
pub mod config;
pub(crate) mod cuentas {
    pub(crate) mod form;
    mod state;
    mod texts;
    pub(crate) mod view;
}
pub mod inicio {
    mod check;
    mod state;
    mod texts;
    pub mod view;
}
mod setup;
pub mod shell;
