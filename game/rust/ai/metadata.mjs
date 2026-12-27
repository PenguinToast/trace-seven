// Join the playable catalog and browser hint estimates with executable Rust
// declarations. See METADATA.md for denominators and limits of each screen.
import { execFileSync } from 'node:child_process'
import { readFileSync, readdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { parseArgs } from 'node:util'
import { cards, formats, cardLegality, formatId, knownFormat } from '../../catalog.ts'
import { historyPools } from '../../formatHistory.ts'
import { cardHints } from '../../registry.ts'

const { values } = parseArgs({ options: {
  json: { type: 'boolean' }, format: { type: 'string', multiple: true },
  side: { type: 'string' }, kind: { type: 'string' }, card: { type: 'string' }, flag: { type: 'string' },
} })
const pool = historyPools.find(p => p.family === 'reboot')
const editions = [...new Set(values.format ?? ['all', ...Object.keys(formats), formatId(pool, '')])]
for (const f of editions) if (f !== 'all' && !knownFormat(f)) throw Error('Unknown format ' + f)
const descriptions = {
  'no-print': 'The playable catalog ID was not found in the compiled Rust catalog.',
  'no-rule': 'There is no Rust definition. Check for a vanilla card or an alternate face.',
  'hint-reference': 'No qualified policy or observation reference found for a declared hint.',
  'probe-reference': 'No direct policy or observation reference found for a positive probe. Inspect intermediary calls.',
  'cash-without-payout': 'A gain or collection has no Ability.payout. Check conditions and costs before treating it as income.',
  'ts-economy': 'TypeScript describes an economy action. The Rust income_abilities iterator is empty.',
  'ts-refill': 'TypeScript describes more immediate credits or draw than the static play_economy quote.',
  'ts-run': 'TypeScript describes a run event. There is no ordinary play_runs step.',
  'ts-ambush': 'TypeScript describes access damage. No ambush probe matched any pile.',
  'ts-optional': 'TypeScript describes a voluntary choice. Inspect callbacks for missing public terms.',
  'ts-callback': 'A browser hint estimate coexists with an unpreviewed callback and no explicit Rust AI hint. Inspect their relationship.',
  'play-callback': 'An event or operation delegates Played to a callback without any of the sampled play instructions, payoffs, install leads or hints.',
  'choice-callback': 'An available optional branch has neither static instructions nor a public preview. Check the live menu.',
}
if (values.flag && !Object.hasOwn(descriptions, values.flag)) throw Error('Unknown flag ' + values.flag)

const ids = Object.keys(cards).sort().filter(id => {
  const c = cards[id]
  return (!values.side || c.side === values.side) && (!values.kind || c.type === values.kind)
    && (!values.card || id === values.card)
    && editions.some(f => f === 'all' || cardLegality(c, f) === 'legal')
})
if (!ids.length) throw Error('No matching prints')
const binary = process.env.TRACE7_METADATA ?? fileURLToPath(new URL('../target/debug/examples/metadata', import.meta.url))
const rows = execFileSync(binary, [], {
  input: ids.join('\n'), encoding: 'utf8', maxBuffer: 64 * 1024 * 1024,
}).trim().split('\n').map(line => JSON.parse(line))
if (rows.length !== ids.length || rows.some((r, i) => r.id !== ids[i])) throw Error('Incomplete Rust inventory')

function declared(r) {
  if (r.error) return []
  const effects = [
    ...r.play,
    ...[...r.abilities, ...r.grants_host].flatMap(a => a.steps),
    ...r.triggers.flatMap(t => [...t.steps, ...t.choice?.yes ?? [], ...t.choice?.no ?? []]),
  ]
  return [...new Set([
    ...effects.map(k => 'Effect::' + k),
    ...r.modifiers.map(k => 'Modifier::' + k),
  ])]
}

// A navigation aid, never a claim of semantic coverage. Intermediaries
// can project a term onto the menu before the policy sees it.
function references(rows) {
  const keys = new Set(rows.flatMap(r => [...declared(r), ...r.hints ?? [], ...r.probes ?? []]))
  const index = Object.fromEntries([...keys].sort().map(k => [k, []]))
  const dir = new URL('../', import.meta.url)
  const files = source => readdirSync(new URL(source, dir), { recursive: true })
    .map(path => source + path.replaceAll('\\', '/'))
    .filter(path => path.endsWith('.rs') && !/\/(tests?|fixtures)(?:\/|\.)/.test(path))
  const paths = [...files('ai/src/'), 'rules/src/observation.rs', ...files('rules/src/observation/')]
  for (const path of paths.sort()) {
    const src = readFileSync(new URL(path, dir), 'utf8')
      .split(/#\[cfg\(test\)\]\s*mod \w+\s*\{/)[0]
    src.split('\n').forEach((line, i) => {
      const code = line.split('//')[0]
      for (const [match, method] of code.matchAll(/\b(?:Effect|Modifier|Hint|Setup|ScoringTool|Optional)::\w+|(?<=\.|::)(\w+)\b/g)) {
        const key = method ?? match
        if (keys.has(key)) index[key].push(path + ':' + (i + 1))
      }
    })
  }
  return index
}
const index = references(rows)

function review(r, ts, kind) {
  if (r.error) return [r.error]
  const probes = new Set(r.probes)
  const unpreviewed = t => t.resolve && !t.preview.length && !t.income && !t.impact && !t.start_loss && !t.tag_payoff
    && !(t.choice?.yes && t.choice?.no)
  const opaque = r.triggers.filter(unpreviewed)
  return Object.entries({
    'hint-reference': r.hints.some(k => !index[k].length),
    'probe-reference': r.probes.some(k => !index[k].length),
    'cash-without-payout': [...r.abilities, ...r.grants_host].some(a => a.cash_instruction && !a.payout),
    'ts-economy': ts.economyAction && !probes.has('income_abilities'),
    'ts-refill': ts.refill && ((!r.variable && ts.refill.credits > r.play_cash) || ts.refill.draw > r.play_draw),
    'ts-run': kind === 'event' && (ts.runDestination || ts.runLane) && !probes.has('play_runs'),
    'ts-ambush': ts.accessDamage && !probes.has('ambush'),
    'ts-optional': (ts.optional || ts.optionalDraw) && opaque.length && !r.hints.some(h => h.startsWith('Optional::')),
    'ts-callback': !r.hints.length && opaque.length && Object.keys(ts).some(k => !k.endsWith('Listener')),
    'play-callback': ['event', 'operation'].includes(kind) && !r.play.length && !r.hints.length
      && !r.modes && !['play_economy', 'play_runs', 'can_damage', 'play_tag_offer', 'install_order'].some(k => probes.has(k))
      && opaque.some(t => t.event === 'Played'),
    'choice-callback': opaque.some(t => t.choice),
  }).filter(([, check]) => check).map(([k]) => k)
}

for (const r of rows) {
  const c = cards[r.id]
  const ts = cardHints[r.id] ?? {}
  Object.assign(r, {
    side: c.side, kind: c.type, title: c.title, ts,
    formats: editions.filter(f => f === 'all' || cardLegality(c, f) === 'legal'),
    flags: review(r, ts, c.type),
  })
}
const count = items => {
  const counts = {}
  for (const k of items) counts[k] = (counts[k] ?? 0) + 1
  return counts
}
function summary(prints) {
  const triggers = prints.flatMap(r => r.triggers ?? [])
  const sum = calc => triggers.reduce((n, t) => n + calc(t), 0)
  return {
    prints: prints.length,
    rules: new Set(prints.filter(r => r.rule).map(r => r.rule)).size,
    hints: prints.filter(r => r.hints?.length).length,
    hintKeys: new Set(prints.flatMap(r => r.hints ?? [])).size,
    positiveProbes: prints.filter(r => r.probes?.length).length,
    ts: prints.filter(r => Object.keys(r.ts).length).length,
    playSteps: prints.reduce((n, r) => n + (r.play?.length ?? 0), 0),
    triggeredSteps: sum(t => t.steps.length - t.resolve),
    resolve: sum(t => t.resolve), contextual: sum(t => t.contextual),
    preview: sum(t => t.preview.length),
    flags: count(prints.flatMap(r => r.flags)),
    kinds: count(prints.map(r => r.kind)),
    hintNames: count(prints.flatMap(r => [...new Set(r.hints)])),
    probeNames: count(prints.flatMap(r => r.probes ?? [])),
    declarations: count(prints.flatMap(declared)),
  }
}
const groups = {}
for (const f of editions) {
  groups[f] = {}
  for (const side of ['corp', 'runner']) {
    const prints = rows.filter(r => r.side === side && r.formats.includes(f))
    if (prints.length) groups[f][side] = summary(prints)
  }
}
const listed = rows.filter(r => !values.flag || r.flags.includes(values.flag))
if (values.json) {
  console.log(JSON.stringify({ descriptions, groups, references: index, prints: listed }))
} else if (values.card || values.flag) {
  for (const r of listed) console.log(JSON.stringify(r))
} else {
  const columns = ['prints', 'rules', 'hints', 'hintKeys', 'positiveProbes', 'ts', 'playSteps', 'triggeredSteps', 'resolve', 'contextual', 'preview']
  console.log(['format','side',...columns].join('\t'))
  for (const [format, sides] of Object.entries(groups)) {
    for (const [side, counts] of Object.entries(sides)) {
      console.log([format, side, ...columns.map(k => counts[k])].join('\t'))
    }
  }
  console.log('\nReview flags across distinct prints (use --flag NAME or --json for the full list)')
  for (const flag of Object.keys(descriptions)) {
    const hits = rows.filter(r => r.flags.includes(flag))
    const examples = [...new Set(hits.map(r => r.rule ?? r.id))].slice(0,5)
    console.log([flag, hits.length, examples.join(', ')].join('\t'))
  }
}
