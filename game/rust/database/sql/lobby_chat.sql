
  CREATE TABLE IF NOT EXISTS lobby_messages (
    n bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    owner text NOT NULL,
    text text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp()
  );
