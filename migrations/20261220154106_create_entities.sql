CREATE TABLE entities (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name TEXT NOT NULL
);

-- The address is stored normalized, so the key makes each one belong to a single entity.
CREATE TABLE entity_senders (
    address TEXT PRIMARY KEY,
    entity_id BIGINT NOT NULL REFERENCES entities (id)
);

CREATE INDEX entity_senders_entity_id ON entity_senders (entity_id);
