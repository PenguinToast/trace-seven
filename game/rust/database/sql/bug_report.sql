
  CREATE TABLE IF NOT EXISTS bug_reports (
    id text PRIMARY KEY,
    created_at timestamptz NOT NULL DEFAULT now(),
    resolved_at timestamptz,
    reporter text NOT NULL,
    description text NOT NULL,
    context jsonb NOT NULL
  );
  CREATE INDEX IF NOT EXISTS bug_reports_quota ON bug_reports(reporter,created_at);
