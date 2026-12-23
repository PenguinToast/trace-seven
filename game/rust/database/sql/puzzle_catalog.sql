
CREATE TABLE IF NOT EXISTS puzzle_catalog (
  id text PRIMARY KEY,
  ordinal bigint GENERATED ALWAYS AS IDENTITY,
  definition jsonb NOT NULL CHECK ((definition->>'id' = id) IS TRUE)
);
