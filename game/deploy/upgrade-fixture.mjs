// Disposable PostgreSQL upgrade fixture. Reproduce the published predecessor
// independently of trace7-init, including its original grants and seed hooks.
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'

const read = path => readFileSync(new URL('../rust/database/' + path, import.meta.url), 'utf8')

// The old ledger hashes the exact fragment bytes in order, with no separator.
// Keep this list frozen even when the current server gains new migrations.
const migrations = [
  'game account', 'auth_cluster legacy_bundle', 'release', 'email', 'bug_report',
  'release_history', 'storage_upgrade attempt', 'lobby_chat', 'replay_sharing',
  'report_path admin', 'release_changes', 'puzzle_catalog', 'bug_report_mail',
  'puzzle_author', 'timing_defaults', 'session_sign_in', 'puzzle_social', 'puzzle_stats',
  'player_card', 'room_defaults', 'join_push', 'start_guard', 'player_rewards',
  'choice_signing', 'match_summary_functions install_match_summary',
  'native', 'native_bootstrap', 'native_archives',
]

function seedPuzzles() {
  const data = file => {
    const bytes = readFileSync(new URL('../puzzles/' + file + '.json', import.meta.url))
    return `convert_from(decode('${bytes.toString('hex')}', 'hex'), 'UTF8')::jsonb`
  }
  return `INSERT INTO puzzle_catalog(id, definition)
    SELECT value->>'id', value FROM jsonb_array_elements(${data('catalog')} || ${data('expansion')})
    WITH ORDINALITY ORDER BY (value->>'difficulty')::numeric, ordinality
    ON CONFLICT (id) DO NOTHING;`
}

export function version28(role) {
  if (typeof role !== 'string' || !/^[a-z_]{1,63}$/.test(role)) throw Error('Invalid fixture role')
  const ledger = read('sql/ledger.tsv').split('\n')
  const commands = migrations.map((files, index) => {
    const parts = files.split(' ').map(name => read((name === 'native' ? '' : 'sql/') + name + '.sql'))
    const digest = createHash('sha256').update(parts.join('')).digest('hex')
    const version = index + 1
    const minimum = version < 27 ? 1 : 27
    const mode = version === 1 || version === 27 ? 'offline' : 'online'
    const seed = { 12: 'Puzzles', 23: 'Rewards', 24: 'SigningKey' }[version] ?? '-'
    if (ledger[index] !== [version, minimum, mode, seed, digest].join('\t'))
      throw Error('Unexpected migration fixture at ' + version)
    // Rewards have no prior games to scan. Generate the disposable key only
    // inside PostgreSQL, so neither the SQL stream nor CI logs contain it.
    const statements = parts.map(sql => sql.trimEnd().endsWith(';') ? sql : sql + ';')
    if (seed === 'Puzzles') statements.push(seedPuzzles())
    if (seed === 'SigningKey') statements.push(read('sql/standalone_signing.sql'))
    statements.push(`INSERT INTO netrunner_migrations(version,minimum_runtime,checksum)
      VALUES (${version},${minimum},'${digest}');`)
    return statements.join('\n')
  })
  return `BEGIN;
    SET LOCAL search_path = public;
    DO $fixture$ BEGIN
      IF current_user = '${role}' OR EXISTS (SELECT FROM pg_class WHERE relnamespace='public'::regnamespace) THEN
        RAISE EXCEPTION 'Expected an empty fixture database and a separate player role';
      END IF;
      EXECUTE format('GRANT CONNECT ON DATABASE %I TO "${role}"', current_database());
    END $fixture$;
    CREATE TABLE netrunner_migrations (
      version integer PRIMARY KEY CHECK (version > 0),
      minimum_runtime integer NOT NULL CHECK (minimum_runtime BETWEEN 1 AND version),
      checksum text NOT NULL
    );
    ${commands.join('\n')}
    INSERT INTO native_bootstrap(task) VALUES ('rooms');
    GRANT USAGE ON SCHEMA public TO "${role}";
    GRANT SELECT, INSERT ON game_releases, game_release_changes TO "${role}";
    GRANT INSERT, SELECT(reporter,created_at) ON bug_reports TO "${role}";
    GRANT SELECT, INSERT, DELETE, UPDATE(attempts,next_attempt,uncertain_since) ON bug_report_mail TO "${role}";
    GRANT SELECT, UPDATE(resolved_at) ON admin_reports TO "${role}";
    GRANT SELECT ON admin_accounts, netrunner_migrations, puzzle_catalog, choice_signing TO "${role}";
    GRANT SELECT, INSERT ON join_push_keys, player_rewards, native_bootstrap, native_archives TO "${role}";
    GRANT SELECT, INSERT, UPDATE(privacy,revision,link_key) ON player_cards TO "${role}";
    GRANT SELECT, INSERT, UPDATE(solved,rewinds,restarts) ON puzzle_stats TO "${role}";
    GRANT EXECUTE ON FUNCTION puzzle_contribution(matches), record_puzzle_stats() TO "${role}";
    GRANT EXECUTE ON FUNCTION match_summary_for(text,text,text,text), record_match_summary() TO "${role}";
    GRANT SELECT, INSERT, DELETE ON lobby_messages, puzzle_snapshots, puzzle_comments, game_start_guards TO "${role}";
    GRANT SELECT, INSERT, UPDATE, DELETE ON puzzle_drafts, rooms, matches, steps, decisions, receipts,
      accounts, sessions, account_attempts, email_verifications, join_push_devices, join_push_deliveries,
      native_rooms, native_matches, native_steps TO "${role}";
    COMMIT;\n`
}
