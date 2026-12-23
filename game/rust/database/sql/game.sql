
  CREATE TABLE IF NOT EXISTS rooms(id text PRIMARY KEY, data text NOT NULL);
  CREATE TABLE IF NOT EXISTS matches(id text PRIMARY KEY, c text NOT NULL, r text NOT NULL, data text NOT NULL);
  CREATE INDEX IF NOT EXISTS matches_c ON matches(c);
  CREATE INDEX IF NOT EXISTS matches_r ON matches(r);
  CREATE TABLE IF NOT EXISTS steps(
    id text, rev integer, parent integer NOT NULL, side text, key text, frame bytea NOT NULL,
    PRIMARY KEY(id,rev)
  );
  CREATE TABLE IF NOT EXISTS decisions(
    id text, rev integer, turn integer, phase text, label text, memory text, PRIMARY KEY(id,rev)
  );
  CREATE TABLE IF NOT EXISTS receipts(
    owner text, id text, hash text NOT NULL, result text NOT NULL, PRIMARY KEY(owner,id)
  );
