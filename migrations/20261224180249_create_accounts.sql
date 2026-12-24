CREATE TABLE accounts (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    entity_id BIGINT NOT NULL REFERENCES entities (id),
    alias TEXT NOT NULL,
    -- The alias lowercased by the service: what two aliases of an entity are compared with.
    alias_key TEXT NOT NULL,
    kind TEXT NOT NULL
        CHECK (kind IN ('savings', 'checking', 'credit_card', 'debit_card', 'digital_wallet')),
    currency TEXT NOT NULL CHECK (currency IN ('CRC', 'USD')),
    last4 TEXT CHECK (last4 ~ '^[0-9]{4}$'),
    mailbox TEXT,
    CHECK (last4 IS NOT NULL OR kind = 'digital_wallet'),
    CONSTRAINT accounts_alias UNIQUE (entity_id, alias_key),
    -- NULLs never collide: wallets without digits are told apart by their alias alone.
    CONSTRAINT accounts_identity UNIQUE (entity_id, kind, currency, last4)
);
