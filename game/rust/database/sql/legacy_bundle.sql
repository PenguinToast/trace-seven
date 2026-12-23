
CREATE TABLE release_bundles (
  path text NOT NULL CHECK (path IN ('/game.js', '/game.css')),
  hash text NOT NULL CHECK (hash ~ '^[0-9a-f]{64}$'),
  body bytea NOT NULL,
  last_release bigint NOT NULL CHECK (last_release >= 0),
  PRIMARY KEY (path, hash)
);
