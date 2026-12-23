
  CREATE TABLE IF NOT EXISTS bug_report_mail (
    report_id text PRIMARY KEY REFERENCES bug_reports(id) ON DELETE CASCADE,
    reply_to text,
    attempts integer NOT NULL DEFAULT 0,
    uncertain_since timestamptz,
    next_attempt timestamptz NOT NULL DEFAULT now()
  );
  CREATE INDEX IF NOT EXISTS bug_report_mail_due ON bug_report_mail(next_attempt, report_id);
