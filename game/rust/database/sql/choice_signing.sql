
  CREATE TABLE IF NOT EXISTS choice_signing (
    id boolean PRIMARY KEY CHECK (id), secret bytea NOT NULL CHECK (octet_length(secret) = 32)
  );
