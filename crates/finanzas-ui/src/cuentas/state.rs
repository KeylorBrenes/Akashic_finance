use super::texts;
use crate::api::entities::EntityError;
use finanzas_contract::Entity;

#[derive(Debug, PartialEq)]
pub(crate) enum Listing {
    Loading,
    Retrying,
    Loaded(Vec<Entity>),
    Failed(EntityError),
}

impl Listing {
    pub(crate) fn from_result(result: Result<Vec<Entity>, EntityError>) -> Self {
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

#[derive(Default)]
pub(crate) struct Queries(u64);

impl Queries {
    pub(crate) fn start(&mut self) -> u64 {
        self.0 += 1;
        self.0
    }

    pub(crate) fn is_latest(&self, ticket: u64) -> bool {
        self.0 == ticket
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

    pub(crate) fn finish(&mut self, result: Result<Entity, EntityError>) -> Result<Entity, Field> {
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

fn failure(error: EntityError) -> (String, Field) {
    match error {
        EntityError::Invalid(detail) if detail == texts::NAME_REQUIRED => (detail, Field::Name),
        EntityError::Invalid(detail) | EntityError::Conflict(detail) => (detail, Field::Senders),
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
        for (error, field, message) in [
            (
                EntityError::Invalid(texts::NAME_REQUIRED.into()),
                Field::Name,
                texts::NAME_REQUIRED,
            ),
            (
                EntityError::Invalid("Agregá al menos un remitente.".into()),
                Field::Senders,
                "Agregá al menos un remitente.",
            ),
            (
                EntityError::Conflict("La dirección a@b.c ya pertenece a otra entidad.".into()),
                Field::Senders,
                "La dirección a@b.c ya pertenece a otra entidad.",
            ),
            (
                EntityError::Network,
                Field::Save,
                "No pude guardar la entidad. Intentá de nuevo.",
            ),
            (
                EntityError::Body,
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
    fn solo_la_consulta_mas_reciente_es_vigente() {
        let mut queries = Queries::default();
        let (old, recent) = (queries.start(), queries.start());
        assert!(!queries.is_latest(old));
        assert!(queries.is_latest(recent));
    }

    #[test]
    fn agrega_la_entidad_solo_a_un_listado_cargado() {
        let mut loaded = Listing::Loaded(vec![]);
        assert!(loaded.add(banco()));
        assert_eq!(loaded, Listing::Loaded(vec![banco()]));
        let mut failed = Listing::Failed(EntityError::Network);
        assert!(!failed.add(banco()));
        assert_eq!(failed, Listing::Failed(EntityError::Network));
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
            Listing::from_result(Err(EntityError::Rejected)),
            Listing::Failed(EntityError::Rejected)
        );
        state = Listing::from_result(Err(EntityError::Network));
        assert!(matches!(state, Listing::Failed(_)));
        assert!(state.retry());
        assert_eq!(state, Listing::Retrying);
        assert!(!state.retry());
        assert_eq!(
            Listing::from_result(Err(EntityError::Body)),
            Listing::Failed(EntityError::Body)
        );
        assert_eq!(Listing::from_result(Ok(vec![])), Listing::Loaded(vec![]));
    }
}
