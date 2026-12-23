
  CREATE TABLE IF NOT EXISTS admin_accounts (
    owner text PRIMARY KEY REFERENCES accounts(owner) ON DELETE CASCADE
  );
  -- Earlier initializers reject extra grants on bug_reports during rollback.
  -- Keep the admin read and close privileges on this updatable view.
  CREATE OR REPLACE VIEW admin_reports AS
    SELECT id, created_at, resolved_at, reporter, description, context FROM bug_reports;
  CREATE INDEX IF NOT EXISTS bug_reports_inbox ON bug_reports ((resolved_at IS NOT NULL), created_at DESC, id DESC);

  -- Pin each pre-upgrade report's line. A rewind may have discarded
  -- the replay head while leaving the reported cursor intact.
  WITH RECURSIVE path AS (
    SELECT s.id, s.rev, s.parent FROM bug_reports b JOIN steps s
      ON s.id=b.context#>>'{position,match}' AND s.rev IN (
        (b.context#>>'{position,step}')::int, (b.context#>>'{position,revision}')::int
      )
      WHERE octet_length(s.frame)>0
    UNION
    SELECT s.id, s.rev, s.parent FROM steps s JOIN path p ON s.id=p.id AND s.rev=p.parent
  )
  UPDATE steps s SET reported=true FROM path p
    WHERE s.id=p.id AND s.rev=p.rev AND s.reported IS NOT TRUE AND octet_length(s.frame)>0;
