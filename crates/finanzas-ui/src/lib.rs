pub mod token;
pub(crate) mod api {
    pub(crate) mod accounts;
    mod client;
    pub(crate) mod entities;
    pub(crate) mod health;
    pub(crate) mod session;
}
pub mod config;
pub(crate) mod cuentas {
    mod account_form;
    pub(crate) mod form;
    mod state;
    mod table;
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
