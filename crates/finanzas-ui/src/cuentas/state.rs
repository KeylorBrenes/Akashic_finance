use super::texts;
use crate::api::{
    accounts::{Book, Source},
    entities::ApiError,
};
use finanzas_contract::{Account, Entity, NewAccount};

impl Book {
    pub(crate) fn add_account(&mut self, account: Account) {
        self.accounts.push(account);
    }
}

#[derive(Debug, PartialEq)]
pub(crate) enum Listing {
    Loading,
    Retrying,
    Loaded(Book),
    Failed(Source, ApiError),
}

impl Listing {
    pub(crate) fn from_result(result: Result<Book, (Source, ApiError)>) -> Self {
        match result {
            Ok(book) => Self::Loaded(book),
            Err((source, error)) => Self::Failed(source, error),
        }
    }

    pub(crate) fn retry(&mut self) -> bool {
        let failed = matches!(self, Self::Failed(..));
        if failed {
            *self = Self::Retrying;
        }
        failed
    }

    pub(crate) fn add(&mut self, entity: Entity) -> bool {
        match self {
            Self::Loaded(book) => book.entities.push(entity),
            _ => return false,
        }
        true
    }
}

/// Whether nothing was written in the entity form: any character counts.
pub(crate) fn untouched_entity(name: &str, senders: &str) -> bool {
    name.is_empty() && senders.is_empty()
}

/// Whether nothing was written or chosen in the account form.
pub(crate) fn untouched_account(account: &NewAccount) -> bool {
    let texts = [
        &account.entity_id,
        &account.alias,
        &account.kind,
        &account.currency,
    ];
    let optional = [&account.last4, &account.mailbox];
    texts
        .into_iter()
        .chain(optional.into_iter().flatten())
        .all(String::is_empty)
}

/// One table row: a text for each column of `texts::COLUMNS`.
pub(crate) type Row = [String; 7];

/// Entities in the order received, each with its accounts; one without accounts keeps a row.
pub(crate) fn rows(book: &Book) -> Vec<Row> {
    let of_entity = |entity: &Entity| {
        let accounts = book.accounts.iter().filter(|a| a.entity_id == entity.id);
        let mut rows: Vec<Row> = accounts.map(|a| row(entity, Some(a))).collect();
        if rows.is_empty() {
            rows.push(row(entity, None));
        }
        rows
    };
    book.entities.iter().flat_map(of_entity).collect()
}

fn row(entity: &Entity, account: Option<&Account>) -> Row {
    let data = |value: Option<&str>| value.unwrap_or(texts::MISSING).to_string();
    [
        entity.name.clone(),
        data(account.map(|a| a.alias.as_str())),
        data(account.map(|a| texts::kind_name(&a.kind))),
        data(account.map(|a| a.currency.as_str())),
        data(account.and_then(|a| a.last4.as_deref())),
        data(account.and_then(|a| a.mailbox.as_deref())),
        entity.senders.join(", "),
    ]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Field {
    Name,
    Senders,
    Save,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum AccountField {
    Entity,
    Alias,
    Kind,
    Currency,
    Last4,
    Mailbox,
    Save,
}

#[derive(Debug, PartialEq)]
pub(crate) enum Submission {
    Idle,
    Saving,
    Failed(String),
}

impl Submission {
    pub(crate) fn start(&mut self) -> bool {
        let idle = !matches!(self, Self::Saving);
        if idle {
            *self = Self::Saving;
        }
        idle
    }

    /// Ends a submission: a failure keeps its message and returns the field to focus.
    pub(crate) fn finish<T, F>(&mut self, result: Result<T, (String, F)>) -> Result<T, F> {
        match result {
            Ok(saved) => {
                *self = Self::Idle;
                Ok(saved)
            }
            Err((message, field)) => {
                *self = Self::Failed(message);
                Err(field)
            }
        }
    }
}

pub(crate) fn entity_failure(error: ApiError) -> (String, Field) {
    match error {
        ApiError::Invalid(detail, field) => match field.as_deref() {
            Some("name") => (detail, Field::Name),
            Some("senders") => (detail, Field::Senders),
            _ => (detail, Field::Save),
        },
        ApiError::Conflict(detail, _) => (detail, Field::Senders),
        other => (texts::save_error(&other, texts::SAVE_FAILED), Field::Save),
    }
}

pub(crate) fn account_failure(error: ApiError) -> (String, AccountField) {
    match error {
        ApiError::Invalid(detail, field) | ApiError::Conflict(detail, field) => {
            (detail, account_field(field.as_deref()))
        }
        other => {
            let message = texts::save_error(&other, texts::ACCOUNT_SAVE_FAILED);
            (message, AccountField::Save)
        }
    }
}

/// The field a Problem Details `field` names.
fn account_field(name: Option<&str>) -> AccountField {
    match name {
        Some("entity_id") => AccountField::Entity,
        Some("alias") => AccountField::Alias,
        Some("kind") => AccountField::Kind,
        Some("currency") => AccountField::Currency,
        Some("last4") => AccountField::Last4,
        Some("mailbox") => AccountField::Mailbox,
        _ => AccountField::Save,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn banco() -> Entity {
        Entity {
            id: "1".into(),
            name: "Banco".into(),
            senders: vec!["a@b.c".into()],
        }
    }

    #[test]
    fn transiciones_del_envio() {
        let mut state = Submission::Idle;
        assert!(state.start());
        assert_eq!(state, Submission::Saving);
        assert!(!state.start());
        let saved = Ok::<_, (String, Field)>(banco());
        assert_eq!(state.finish(saved), Ok(banco()));
        assert_eq!(state, Submission::Idle);
        let invalid = |field: Option<&str>| {
            ApiError::Invalid("Revisá el dato.".into(), field.map(String::from))
        };
        for (error, field, message) in [
            (invalid(Some("name")), Field::Name, "Revisá el dato."),
            (invalid(Some("senders")), Field::Senders, "Revisá el dato."),
            (invalid(None), Field::Save, "Revisá el dato."),
            (invalid(Some("otro")), Field::Save, "Revisá el dato."),
            (
                ApiError::Conflict("Ya existe.".into(), None),
                Field::Senders,
                "Ya existe.",
            ),
            (
                ApiError::Network,
                Field::Save,
                "No pude guardar la entidad. Intentá de nuevo.",
            ),
            (
                ApiError::Body,
                Field::Save,
                "No pude guardar la entidad. Intentá de nuevo.",
            ),
        ] {
            assert!(state.start());
            let failed = Err::<Entity, _>(entity_failure(error));
            assert_eq!(state.finish(failed), Err(field));
            assert_eq!(state, Submission::Failed(message.into()));
            assert!(state.start(), "se puede reintentar tras un error");
            state = Submission::Idle;
        }
    }

    #[test]
    fn cada_error_del_alta_de_cuenta_tiene_su_mensaje_y_su_campo() {
        let failed = "No pude guardar la cuenta. Intentá de nuevo.";
        let rejected = "La API rechazó el token de este cliente";
        let at = |field: &str| Some(field.to_string());
        for (field, expected) in [
            (at("entity_id"), AccountField::Entity),
            (at("alias"), AccountField::Alias),
            (at("kind"), AccountField::Kind),
            (at("currency"), AccountField::Currency),
            (at("last4"), AccountField::Last4),
            (at("mailbox"), AccountField::Mailbox),
            (at("otro"), AccountField::Save),
            (None, AccountField::Save),
        ] {
            for error in [ApiError::Invalid, ApiError::Conflict] {
                let error = error("Corregí.".into(), field.clone());
                assert_eq!(account_failure(error), ("Corregí.".into(), expected));
            }
        }
        for (error, message) in [
            (ApiError::Network, failed),
            (ApiError::Http, failed),
            (ApiError::Body, failed),
            (ApiError::Rejected, rejected),
        ] {
            let expected = (message.to_string(), AccountField::Save);
            assert_eq!(account_failure(error), expected);
        }
    }

    #[test]
    fn agrega_la_cuenta_al_final_de_las_de_su_entidad() {
        let mut loaded = book(vec![banco()], vec![account("1", "a")]);
        loaded.add_account(account("1", "b"));
        let aliases: Vec<_> = rows(&loaded).into_iter().map(|r| r[1].clone()).collect();
        assert_eq!(aliases, ["a", "b"]);
    }

    #[test]
    fn agrega_la_entidad_solo_a_un_listado_cargado() {
        let mut loaded = Listing::Loaded(book(vec![], vec![]));
        assert!(loaded.add(banco()));
        assert_eq!(loaded, Listing::Loaded(book(vec![banco()], vec![])));
        let mut failed = Listing::Failed(Source::Entities, ApiError::Network);
        assert!(!failed.add(banco()));
        assert_eq!(failed, Listing::Failed(Source::Entities, ApiError::Network));
    }

    #[test]
    fn transiciones_del_listado() {
        let loaded = || book(vec![banco()], vec![account("1", "Diaria")]);
        let empty = || book(vec![], vec![]);
        let failed = |error| (Source::Accounts, error);
        let mut state = Listing::Loading;
        assert!(!state.retry());
        assert_eq!(
            Listing::from_result(Ok(loaded())),
            Listing::Loaded(loaded())
        );
        assert_eq!(Listing::from_result(Ok(empty())), Listing::Loaded(empty()));
        assert_eq!(
            Listing::from_result(Err(failed(ApiError::Rejected))),
            Listing::Failed(Source::Accounts, ApiError::Rejected)
        );
        state = Listing::from_result(Err(failed(ApiError::Network)));
        assert!(matches!(state, Listing::Failed(..)));
        assert!(state.retry());
        assert_eq!(state, Listing::Retrying);
        assert!(!state.retry());
    }

    fn book(entities: Vec<Entity>, accounts: Vec<Account>) -> Book {
        Book { entities, accounts }
    }

    fn entity(id: &str, name: &str) -> Entity {
        Entity {
            id: id.into(),
            name: name.into(),
            senders: vec!["a@b.c".into(), "d@e.f".into()],
        }
    }

    fn account(entity_id: &str, alias: &str) -> Account {
        Account {
            id: alias.into(),
            entity_id: entity_id.into(),
            alias: alias.into(),
            kind: "debit_card".into(),
            currency: "CRC".into(),
            last4: Some("0382".into()),
            mailbox: Some("yo@x.y".into()),
        }
    }

    #[test]
    fn decide_las_filas_de_la_tabla() {
        let senders = "a@b.c, d@e.f";
        let row = |entity: &str, alias: &str| {
            [entity, alias, "Débito", "CRC", "0382", "yo@x.y", senders].map(String::from)
        };
        let none = |entity: &str| [entity, "—", "—", "—", "—", "—", senders].map(String::from);
        let wallet = Account {
            kind: "digital_wallet".into(),
            currency: "USD".into(),
            last4: None,
            mailbox: None,
            ..account("1", "Monedero")
        };
        let digital = [
            "Banco",
            "Monedero",
            "Billetera digital",
            "USD",
            "—",
            "—",
            senders,
        ]
        .map(String::from);
        let banco = || entity("1", "Banco");
        for (entities, accounts, expected) in [
            (vec![], vec![], vec![]),
            (vec![banco()], vec![], vec![none("Banco")]),
            (
                vec![banco(), entity("2", "Wink")],
                vec![account("2", "c"), account("1", "b"), account("1", "a")],
                vec![row("Banco", "b"), row("Banco", "a"), row("Wink", "c")],
            ),
            (vec![banco()], vec![wallet], vec![digital]),
            (
                vec![banco(), entity("2", "Banco")],
                vec![account("2", "c")],
                vec![none("Banco"), row("Banco", "c")],
            ),
            (
                vec![banco()],
                vec![account("9", "huérfana")],
                vec![none("Banco")],
            ),
        ] {
            assert_eq!(rows(&book(entities, accounts)), expected);
        }
    }

    #[test]
    fn un_solo_caracter_o_una_sola_opcion_ya_no_esta_intacto() {
        assert!(untouched_entity("", ""));
        for (name, senders) in [(" ", ""), ("", " "), ("", "\n")] {
            assert!(!untouched_entity(name, senders), "{name:?} {senders:?}");
        }
        for field in 0..6 {
            for text in [" ", "7"] {
                let mut written = <[String; 6]>::default();
                written[field] = text.into();
                assert!(!untouched_account(&new_account(written)), "{field}");
            }
        }
        assert!(untouched_account(&new_account(Default::default())));
    }

    fn new_account(written: [String; 6]) -> NewAccount {
        let [entity_id, alias, kind, currency, last4, mailbox] = written;
        NewAccount {
            entity_id,
            alias,
            kind,
            currency,
            last4: Some(last4),
            mailbox: Some(mailbox),
        }
    }

    proptest! {
        #[test]
        fn esta_intacto_solo_con_todos_los_textos_vacios(
            written in proptest::array::uniform6(prop_oneof![Just(String::new()), ".{0,4}"]),
        ) {
            let empty = written.iter().all(String::is_empty);
            let entity = untouched_entity(&written[0], &written[1]);
            prop_assert_eq!(entity, written[0].is_empty() && written[1].is_empty());
            prop_assert_eq!(untouched_account(&new_account(written)), empty);
        }

        #[test]
        fn el_detalle_de_la_api_llega_intacto_y_un_campo_ajeno_va_a_guardar(
            detail in ".{0,40}",
            field in "[A-Z]{0,8}",
        ) {
            let error = ApiError::Conflict(detail.clone(), Some(field));
            prop_assert_eq!(account_failure(error), (detail, AccountField::Save));
        }

        #[test]
        fn cada_cuenta_sale_una_vez_y_toda_entidad_aparece(
            count in 0..5usize,
            owners in proptest::collection::vec(0..7usize, 0..12),
        ) {
            let entities = (0..count).map(|i| entity(&i.to_string(), &format!("e{i}")));
            let accounts = owners
                .iter()
                .enumerate()
                .map(|(n, owner)| account(&owner.to_string(), &format!("c{n}")));
            let rows = rows(&book(entities.collect(), accounts.collect()));
            for i in 0..count {
                let name = format!("e{i}");
                prop_assert!(rows.iter().any(|row| row[0] == name));
            }
            for (n, owner) in owners.iter().enumerate() {
                let alias = format!("c{n}");
                let found: Vec<_> = rows.iter().filter(|row| row[1] == alias).collect();
                prop_assert_eq!(found.len(), usize::from(*owner < count));
                let entity = format!("e{owner}");
                prop_assert!(found.iter().all(|row| row[0] == entity));
            }
        }
    }
}
