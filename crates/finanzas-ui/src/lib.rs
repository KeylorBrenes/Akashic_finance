pub mod token;
mod api {
    pub(crate) mod entities;
    pub(crate) mod health;
    pub(crate) mod session;
}
pub mod config;
pub mod inicio {
    mod check;
    mod state;
    mod texts;
    pub mod view;
}
