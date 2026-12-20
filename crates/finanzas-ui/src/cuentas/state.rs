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
