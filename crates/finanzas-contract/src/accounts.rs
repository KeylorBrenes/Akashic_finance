use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Account {
    pub id: String,
    pub entity_id: String,
    pub alias: String,
    pub kind: String,
    pub currency: String,
    pub last4: Option<String>,
    pub mailbox: Option<String>,
}

// No `Debug`: before validation `last4` may hold a whole card number, which is never printed.
#[derive(PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct NewAccount {
    pub entity_id: String,
    pub alias: String,
    pub kind: String,
    pub currency: String,
    pub last4: Option<String>,
    pub mailbox: Option<String>,
}
