
    WITH members AS (
      SELECT * FROM pg_roles WHERE pg_has_role($1::name, oid, 'MEMBER')
    ), namespaces AS (
      SELECT * FROM pg_namespace WHERE nspname !~ '^pg_(toast_)?temp_'
    ), objects AS (
      SELECT c.* FROM pg_class c JOIN namespaces n ON n.oid = c.relnamespace
      WHERE n.nspname = current_schema()
    )
    SELECT EXISTS (
      SELECT FROM members WHERE rolsuper OR rolcreaterole OR rolcreatedb OR rolreplication
        OR rolbypassrls OR left(rolname, 3) = 'pg_' OR ($2::boolean AND rolname IN (current_user, session_user))
    ) AS admin, EXISTS (
      SELECT FROM members m WHERE
        m.oid = (SELECT datdba FROM pg_database WHERE datname = current_database())
        OR has_database_privilege(m.oid, current_database(), 'CREATE')
        OR EXISTS (SELECT FROM namespaces n WHERE n.nspowner = m.oid OR has_schema_privilege(m.oid, n.oid, 'CREATE'))
        OR EXISTS (SELECT FROM objects c WHERE c.relowner = m.oid)
        OR EXISTS (SELECT FROM pg_proc p WHERE p.proowner = m.oid AND p.pronamespace = current_schema()::regnamespace)
    ) AS ddl, (
      SELECT c.relname FROM members m CROSS JOIN objects c
      WHERE (c.relkind IN ('r', 'p') OR (c.relkind = 'v' AND c.relname IN ('admin_reports','archived_matches'))) AND (
        has_table_privilege(m.oid, c.oid, 'TRUNCATE, TRIGGER')
        OR has_any_column_privilege(m.oid, c.oid, 'REFERENCES')
        OR (c.relname IN ('release_bundles','choice_signing','puzzle_catalog','netrunner_migrations','game_releases','game_release_changes','bug_reports','admin_accounts','join_push_keys','player_rewards','native_bootstrap','archived_matches','trace7_archive_transition') AND (
          has_table_privilege(m.oid, c.oid, 'DELETE') OR has_any_column_privilege(m.oid, c.oid, 'UPDATE')
        ))
        OR (c.relname IN ('release_bundles','choice_signing','puzzle_catalog','netrunner_migrations','admin_accounts','admin_reports','archived_matches','trace7_archive_transition')
          AND has_any_column_privilege(m.oid, c.oid, 'INSERT'))
        -- Schema 28 writers had INSERT during backfill. Only tolerate it
        -- during the owner's initial check, before the offline revocation.
        OR (c.relname = 'native_archives' AND (
          has_table_privilege(m.oid, c.oid, 'DELETE')
          OR (has_any_column_privilege(m.oid, c.oid, 'INSERT')
            AND NOT ($2::boolean AND to_regclass('archived_matches') IS NULL))
          OR EXISTS (
            SELECT FROM pg_attribute a WHERE a.attrelid = c.oid AND a.attnum > 0 AND NOT a.attisdropped
              AND a.attname NOT IN ('claimed_name','abandoned','replay_links')
              AND has_column_privilege(m.oid, c.oid, a.attnum, 'UPDATE')
          )
        ))
        OR (c.relname IN ('lobby_messages','puzzle_snapshots','puzzle_comments','game_start_guards') AND has_any_column_privilege(m.oid, c.oid, 'UPDATE'))
        OR (c.relname = 'player_cards' AND (
          has_table_privilege(m.oid, c.oid, 'DELETE') OR has_column_privilege(m.oid, c.oid, 'owner', 'UPDATE')
        ))
        OR (c.relname = 'puzzle_stats' AND (
          has_table_privilege(m.oid, c.oid, 'DELETE') OR has_column_privilege(m.oid, c.oid, 'puzzle', 'UPDATE')
          OR has_column_privilege(m.oid, c.oid, 'player', 'UPDATE')
        ))
        OR (c.relname = 'bug_report_mail' AND (
          has_column_privilege(m.oid, c.oid, 'report_id', 'UPDATE') OR has_column_privilege(m.oid, c.oid, 'reply_to', 'UPDATE')
        ))
        OR (c.relname = 'bug_reports' AND EXISTS (
          SELECT FROM pg_attribute a WHERE a.attrelid = c.oid AND a.attnum > 0 AND NOT a.attisdropped
            AND a.attname NOT IN ('reporter','created_at') AND has_column_privilege(m.oid, c.oid, a.attnum, 'SELECT')
        ))
        OR (c.relname = 'admin_reports' AND (
          has_table_privilege(m.oid, c.oid, 'DELETE') OR EXISTS (
            SELECT FROM pg_attribute a WHERE a.attrelid = c.oid AND a.attnum > 0 AND NOT a.attisdropped
              AND a.attname <> 'resolved_at' AND has_column_privilege(m.oid, c.oid, a.attnum, 'UPDATE')
          )
        ))
      ) LIMIT 1
    ) AS excess
