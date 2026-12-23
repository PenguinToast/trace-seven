
  CREATE TABLE IF NOT EXISTS player_rewards (
    owner text NOT NULL,
    id text NOT NULL,
    PRIMARY KEY (owner, id)
  );
