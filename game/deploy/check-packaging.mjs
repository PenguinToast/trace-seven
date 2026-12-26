import { readFileSync, readdirSync } from 'node:fs'
import { posix as path } from 'node:path'
import ts from 'typescript'
import { beforeTranslations, rulesAudit, rulesSuite } from '../rulingChecks.mjs'
import { contextFilter, stageFiles } from './stage-files.mjs'

const read = file => readFileSync(file, 'utf8')
function* sources(dir = '.') {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const file = path.join(dir, entry.name)
    if (entry.name.startsWith('.') || entry.name === 'node_modules' || file === 'public' ||
        file === 'rust/recurrent' || (file.startsWith('rust/') && entry.name === 'target') ||
        file === 'bench/rust/target') continue
    if (entry.isDirectory()) yield* sources(file)
    else if (entry.isFile()) yield file
  }
}

// The game uses explicit relative paths. Type-only declarations don't
// load a module, but side effects and re-exports do. JSON and CSS are leaves.
const imports = new Map()
const script = /\.[cm]?[jt]sx?$/

function moduleURL(node) {
  return node && ts.isPropertyAccessExpression(node) && node.name.text === 'url' &&
    ts.isMetaProperty(node.expression) && node.expression.keywordToken === ts.SyntaxKind.ImportKeyword
}

function dependencies(file) {
  if (imports.has(file)) return imports.get(file)
  const edges = new Set()
  function add(spec, dynamic = false) {
    if (!spec || !ts.isStringLiteralLike(spec) || !spec.text.startsWith('.')) return
    // Only local builds and the development server read the card archives.
    if (dynamic && file === 'build.mjs' && spec.text === './deploy/stage-media.mjs') return
    if (dynamic && file === 'server/files.ts' && spec.text === './archiveFaces.ts') return
    edges.add(path.join(path.dirname(file), spec.text))
  }
  function visit(node) {
    if (ts.isImportDeclaration(node) && !node.importClause?.isTypeOnly) add(node.moduleSpecifier)
    else if (ts.isExportDeclaration(node) && !node.isTypeOnly) add(node.moduleSpecifier)
    else if (ts.isCallExpression(node) || ts.isNewExpression(node)) {
      const [spec, base] = node.arguments ?? []
      if (node.expression.kind === ts.SyntaxKind.ImportKeyword) add(spec, true)
      else if (ts.isIdentifier(node.expression) && node.expression.text === 'require') add(spec)
      // register(path, import.meta.url) and new URL(path, import.meta.url)
      // can start loaders and workers with their own dependency graphs.
      // Non-script URLs can refer to generated or bind-mounted assets.
      else if (moduleURL(base) && ts.isStringLiteralLike(spec) && script.test(spec.text)) add(spec)
    }
    ts.forEachChild(node, visit)
  }
  if (script.test(file)) visit(ts.createSourceFile(file, read(file), ts.ScriptTarget.Latest))
  // Cargo validates explicitly declared example targets even for a --bin build.
  if (file === 'rust/live/Cargo.toml') edges.add('rust/live/examples/coverage.rs')
  if (file.endsWith('.rs')) {
    // Generated OUT_DIR files have no source path. Cargo build scripts
    // declare their JSON inputs relative to the manifest directory.
    const source = read(file)
    for (const [, ref] of source.matchAll(/include_(?:bytes|str)!\(\s*"([^"]+)"/g))
      edges.add(path.join(path.dirname(file), ref))
    if (file === 'rust/database/src/native/schema/sql.rs') {
      for (const [, name] of source.matchAll(/\bddl!\(\s*"([^"]+)"/g))
        edges.add('rust/database/sql/' + name + '.sql')
    }
    if (file.endsWith('/build.rs')) {
      for (const [, ref] of source.matchAll(/\b(?:input|emit)\(\s*"([^"]+\.json)"/g))
        edges.add(path.join(path.dirname(file), ref))
    }
  }
  imports.set(file, edges)
  return edges
}

const files = [...sources()]
const recipe = 'deploy/Dockerfile'
const ignore = recipe + '.dockerignore'
const includes = contextFilter(read(ignore))
// CI has no training checkout. Still catch accidental widening of the
// release context by exercising every wildcard used for a Rust crate.
for (const file of ['Cargo.toml', 'build.rs', 'src/main.rs', 'src/catalog.json', 'src/query.sql']) {
  if (includes('game/rust/recurrent/' + file)) throw Error('Local training workspace admitted to build context')
}
const { stages, context } = stageFiles(files, read(recipe), read(ignore))
const { scripts } = JSON.parse(read('package.json'))
const programPaths = command => command.split(/\s+/).filter(arg => /\.(mjs|tsx?)$/.test(arg))

// Keep checkpoints at the RUN, even when later COPY instructions add files
// to the same stage. In particular, audit:log doesn't have the full server.
function at(stage, command) {
  const matches = stages.get(stage).runs.filter(run => run.command.includes(command))
  if (matches.length !== 1) throw Error('Expected one ' + command + ' in ' + stage)
  return matches[0]
}

function check(label, { files: available }, roots) {
  if (!roots.length) throw Error('No entry points for ' + label)
  // Map iteration visits new entries in insertion order, giving the shortest
  // chain to each missing file even in graphs with shared helpers and cycles.
  const parents = new Map(roots.map(root => [path.normalize(root), null]))
  for (const [file] of parents) {
    if (!available.has(file)) {
      const chain = []
      for (let p = file; p; p = parents.get(p)) chain.unshift(p)
      const reason = context.has(file) ? 'missing from stage'
        : files.includes(file) ? 'excluded by Dockerfile.dockerignore' : 'missing source file'
      console.error(label + ' → ' + chain.join(' → ') + ' (' + reason + ')')
      process.exitCode = 1
      continue
    }
    for (const dep of dependencies(file)) if (!parents.has(dep)) parents.set(dep, file)
  }
}

const catalog = at('catalog', 'node ')
check('Media paths', catalog, programPaths(catalog.command))
const media = at('media', 'node ')
check('Media export', media, programPaths(media.command))
const redirects = at('redirects', 'node ')
check('Media redirects', redirects, programPaths(redirects.command))
check('Delta decoder', at('handoff', 'media_handoff.py'), ['deploy/stream-media.mjs'])
check('Log audit', at('log-audit', 'npm run audit:log'), programPaths(scripts['audit:log']))
check('Gameplay assertions', at('gameplay', 'rulingChecks.mjs'), [
  'rulingChecks.mjs', rulesAudit, ...rulesSuite(files).filter(beforeTranslations),
])
const browserTrust = ['rust/asset-config.ts', 'rust/assets/browser.json']
check('Source checks', at('checked', 'npm run check'), [
  ...browserTrust,
  ...programPaths(scripts.check), recipe, ignore, 'tsconfig.json', 'tests/recovery/installation.mjs', 'deploy/test-stage-media.mjs',
  ...files.filter(f => /^tests\/ai\/.*\.test\.ts$/.test(f)),
])
check('Browser build', at('browser', 'npm run build'), [
  ...browserTrust,
  ...programPaths(scripts.build), 'main.tsx', rulesAudit, ...rulesSuite(files),
])
const client = stages.get('native-client')
check('Native release probe', client, ['deploy/check-native.mjs', 'data/decks.json'])
if ([...client.files].some(f => f === 'server.ts' || /^(server|tests\/server|rust\/database)\//.test(f)))
  throw Error('The probe must run independently of server sources and schema files')
const compiler = at('native-compiler', 'cargo build')
// The checked stage includes the browser allowlist and database inputs.
// From a checkout also follow every Cargo source, SQL and embedded catalog.
check('Native compiler', compiler, [
  'rust/assets/browser.json',
  ...['baseline.sql', 'check_role.sql', 'grants.sql', 'ledger.tsv', 'native_summary.sql', 'retired_store.sql'].map(f => 'rust/database/sql/' + f),
  ...files.filter(file => /^rust\/(?:Cargo\.lock|(?:.*\/)?(?:Cargo\.toml|build\.rs|src\/.*\.rs))$/.test(file)),
])
if ([...compiler.files].some(file => script.test(file)) || /\b(?:bun|node)\b/.test(compiler.command))
  throw Error('The native compiler must build independently of JavaScript and TypeScript')
check('Native tests', at('native-tests', 'deploy/ci_native_tests.sh'), [
  'deploy/ci_native_tests.sh',
  ...files.filter(file => /^rust\/live\/tests\/recovery(?:\.rs|\/.*\.(?:rs|json))$/.test(file) ||
    /^rust\/archive\/tests\/recovery(?:\.rs|\/(?:.*\.rs|owner_forks\.json))$/.test(file)),
  'tests/recovery/positions.br', 'tests/recovery/cases.json', 'tests/recovery/coverage.json',
  'tests/server/printIds.json', 'bench/historicalWorlds.json',
])
const nativeViews = at('native-views', 'node --experimental-strip-types tests/checkNativeViews.ts /tmp/trace7-wire')
check('Native view decoding', nativeViews, programPaths(nativeViews.command))
check('Native version stamp', stages.get('native-site'), ['version.ts'])
const runtime = stages.get('runtime')
check('Production', runtime, ['server/releaseNotes.json', ...files.filter(f => f.startsWith('data/languages/'))])
if (runtime.cmd.join(' ') !== '/usr/local/bin/trace7-server' || [...runtime.files].some(f => script.test(f) || f.startsWith('rust/')))
  throw Error('Production must start the compiled Rust server without server sources')
const mounted = at('browser-tests', '--test ./tests/media/')
check('Offline media tests', mounted, files.filter(f => /^tests\/media\/[^/]+\.test\.ts$/.test(f)))
if (!process.exitCode) {
  const { verifyBrowser } = await import('../rust/asset-config.ts')
  verifyBrowser()
  // The checked stage has the catalog but only mounts voice clips. Validate
  // the paths the exporter will need without copying the media into it.
  const { mediaPaths } = await import('./media-paths.mjs')
  for (const route of mediaPaths()) {
    if (route.startsWith('/historical/')) continue // generated from the face archive
    const file = (route.startsWith('/art/') ? 'library' : 'game/public') + route
    if (!includes(file)) throw Error('Media export needs ' + file + ' but ' + ignore + ' excludes it')
  }
  console.log('Verified Docker media paths and source imports for ' + imports.size + ' files.')
}
