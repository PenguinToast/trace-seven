
  CREATE TABLE game_release_changes (
    change_id text PRIMARY KEY,
    number bigint NOT NULL REFERENCES game_releases(number)
  );
  INSERT INTO game_release_changes(change_id, number)
    SELECT notes_id, number FROM game_releases WHERE notes_id IS NOT NULL;
