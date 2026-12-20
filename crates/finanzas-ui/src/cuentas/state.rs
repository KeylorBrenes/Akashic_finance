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
        match result {
            Ok(entities) => Self::Loaded(entities),
            Err(error) => Self::Failed(error),
        }
    }

    pub(crate) fn retry(&mut self) -> bool {
        if matches!(self, Self::Failed(_)) {
            *self = Self::Retrying;
            true
        } else {
            false
        }
    }

    pub(crate) fn is_error(&self) -> bool {
        matches!(self, Self::Failed(_))
    }

    pub(crate) fn shows_retry(&self) -> bool {
        matches!(self, Self::Failed(_) | Self::Retrying)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transiciones_del_listado() {
        let entity = Entity {
            id: "1".into(),
            name: "Banco".into(),
            senders: vec!["a@b.c".into()],
        };
        let mut state = Listing::Loading;
        assert!(!state.is_error());
        assert!(!state.shows_retry());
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
        assert!(state.is_error());
        assert!(state.shows_retry());
        assert!(state.retry());
        assert_eq!(state, Listing::Retrying);
        assert!(!state.is_error());
        assert!(state.shows_retry());
        assert!(!state.retry());
        assert_eq!(
            Listing::from_result(Err(EntityError::Body)),
            Listing::Failed(EntityError::Body)
        );
        assert_eq!(Listing::from_result(Ok(vec![])), Listing::Loaded(vec![]));
    }
}
