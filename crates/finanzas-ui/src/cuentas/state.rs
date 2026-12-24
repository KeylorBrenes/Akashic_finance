use super::texts;
use crate::api::entities::ApiError;
use finanzas_contract::Entity;

#[derive(Debug, PartialEq)]
pub(crate) enum Listing {
    Loading,
    Retrying,
    Loaded(Vec<Entity>),
    Failed(ApiError),
}

impl Listing {
    pub(crate) fn from_result(result: Result<Vec<Entity>, ApiError>) -> Self {
        result.map(Self::Loaded).unwrap_or_else(Self::Failed)
    }

    pub(crate) fn retry(&mut self) -> bool {
        let failed = matches!(self, Self::Failed(_));
        if failed {
            *self = Self::Retrying;
        }
        failed
    }

    pub(crate) fn add(&mut self, entity: Entity) -> bool {
        match self {
            Self::Loaded(entities) => entities.push(entity),
            _ => return false,
        }
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Field {
    Name,
    Senders,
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

    pub(crate) fn finish(&mut self, result: Result<Entity, ApiError>) -> Result<Entity, Field> {
        match result {
            Ok(entity) => {
                *self = Self::Idle;
                Ok(entity)
            }
            Err(error) => {
                let (message, field) = failure(error);
                *self = Self::Failed(message);
                Err(field)
            }
        }
    }
}

fn failure(error: ApiError) -> (String, Field) {
    match error {
        ApiError::Invalid(detail, field) => match field.as_deref() {
            Some("name") => (detail, Field::Name),
            Some("senders") => (detail, Field::Senders),
            _ => (detail, Field::Save),
        },
        ApiError::Conflict(detail) => (detail, Field::Senders),
        other => (texts::save_error(&other), Field::Save),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(state.finish(Ok(banco())), Ok(banco()));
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
                ApiError::Conflict("Ya existe.".into()),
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
            assert_eq!(state.finish(Err(error)), Err(field));
            assert_eq!(state, Submission::Failed(message.into()));
            assert!(state.start(), "se puede reintentar tras un error");
            state = Submission::Idle;
        }
    }

    #[test]
    fn agrega_la_entidad_solo_a_un_listado_cargado() {
        let mut loaded = Listing::Loaded(vec![]);
        assert!(loaded.add(banco()));
        assert_eq!(loaded, Listing::Loaded(vec![banco()]));
        let mut failed = Listing::Failed(ApiError::Network);
        assert!(!failed.add(banco()));
        assert_eq!(failed, Listing::Failed(ApiError::Network));
    }

    #[test]
    fn transiciones_del_listado() {
        let entity = Entity {
            id: "1".into(),
            name: "Banco".into(),
            senders: vec!["a@b.c".into()],
        };
        let mut state = Listing::Loading;
        assert!(!state.retry());
        assert_eq!(
            Listing::from_result(Ok(vec![entity])),
            Listing::Loaded(vec![Entity {
                id: "1".into(),
                name: "Banco".into(),
                senders: vec!["a@b.c".into()],
            }])
        );
        assert_eq!(Listing::from_result(Ok(vec![])), Listing::Loaded(vec![]));
        assert_eq!(
            Listing::from_result(Err(ApiError::Rejected)),
            Listing::Failed(ApiError::Rejected)
        );
        state = Listing::from_result(Err(ApiError::Network));
        assert!(matches!(state, Listing::Failed(_)));
        assert!(state.retry());
        assert_eq!(state, Listing::Retrying);
        assert!(!state.retry());
        assert_eq!(
            Listing::from_result(Err(ApiError::Body)),
            Listing::Failed(ApiError::Body)
        );
        assert_eq!(Listing::from_result(Ok(vec![])), Listing::Loaded(vec![]));
    }
}
