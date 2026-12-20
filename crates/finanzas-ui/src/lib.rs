pub mod token;
pub mod api {
    pub mod entities;
    pub(crate) mod health;
    pub(crate) mod session;
}
pub mod config;
pub mod cuentas {
    mod state;
    mod texts;
    pub mod view;
}
pub mod inicio {
    mod check;
    mod state;
    mod texts;
    pub mod view;
}
pub mod shell;
