// Interpose only at the boundary where a live or restored decision receives
// its answer. All fixtures, costs, nested effects, and assertions run normally.
import { registerHooks } from 'node:module'
import { readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { cases, after, cleanup } from './constructedCases.mjs'

registerHooks({
  resolve(name, context, next) {
    if (name === 'node:test')
      return { shortCircuit: true, url: new URL('./constructedCases.mjs', import.meta.url).href }
    return next(name, context)
  },
  load(url, context, next) {
    if (!url.endsWith('/engine/effects.ts')) return next(url, context)
    let source = readFileSync(new URL(url), 'utf8')
    for (const [old, replacement] of [
      ['offer.take(index, decision)', 'offer.take(globalThis.choiceTrial(choice, data, decision, index), decision)'],
      [
        'answers.get(decision)!(index, decision)',
        'answers.get(decision)!(globalThis.choiceTrial(choice, selection, decision, index), decision)',
      ],
    ]) {
      if (source.split(old).length !== 2) throw Error('Decision boundary changed: ' + old)
      source = source.replace(old, replacement)
    }
    return { shortCircuit: true, format: 'module-typescript', source }
  },
})
const { choiceValue, publicDesign } = await import('../../engine/api.ts')
const { cards } = await import('../../catalog.ts')
const { selectionKey } = await import('../../engine/decisionIdentity.ts')
const { catalog } = await import('../../engine/effects.ts')
for (const dir of ['engine', 'rulings']) {
  for (const f of readdirSync('tests/' + dir)
    .filter(f => f.endsWith('.test.ts'))
    .sort()) {
    const file = 'tests/' + dir + '/' + f
    const begin = cases.length
    await import(pathToFileURL(resolve(file)).href)
    for (const t of cases.slice(begin)) t.file = file
  }
}

const routeAudit = process.argv.includes('--routes')
const catalogOnly = process.argv.includes('--catalog')
const { privateBoard } = await import('../../server/model.ts')
const { routes } = await import('./interactionRoutes.mjs')
const { semanticIds } = await import('../../engine/choices.ts')
const routeErrors = new Set()
let decisions = 0,
  buttons = 0
const designs = new Set()
const constructed = new Set(
  Object.values(cards)
    .filter(c => c.formats.includes('unlimited'))
    .map(c => c.id),
)
function checkRoutes(c, data, d) {
  const g = data.g ?? data.reactions?.g ?? data.breach?.g ?? data.trigger?.g
  if (!g?.project || g.cardPoolVersion < 6) return
  const old = g.current
  try {
    semanticIds(d)
    g.current = d
    const v = privateBoard(g.project(d.side, false), d.side)
    for (const [a] of routes(v)) {
      if (constructed.has(a.id)) designs.add(a.id)
      buttons++
    }
    decisions++
    const id = c.card ?? data.p?.id ?? d.focus?.id
    if (constructed.has(id)) designs.add(id)
    if (
      data.handCard &&
      !v.actions.some(a => a.card === data.handCard.uid) &&
      !v.unavailable?.[data.handCard.uid]?.some(a => a.reason?.key)
    )
      throw Error('No hand offer or reason for ' + id)
  } catch (error) {
    const key = [test.name, selectionKey(c), error.message.slice(0, 240)].join('\t')
    routeErrors.add(key)
  } finally {
    g.current = old
  }
}
const offered = new Map(),
  reached = new Set()
let test, occurrence, trial
// Numeric modes of these printed choices select different instructions,
// not quantities. Keep them separate even when both numbers are positive.
const enumerated = new Set([
  'income-or-damage',
  'pile',
  'ice-subtype',
  'secret-facility',
  'run-income',
  'secret-bid',
  'guess',
])
const classify = (o, c) => {
  if (o[publicDesign] || cards[o[choiceValue]]) return '#name'
  if (o.answer != null) return o.answer ? 'yes' : 'no'
  if (o.kind === 'select' || o.cardPick || o.card || o.cardTarget) return '#target'
  const value = o.mode ?? o[choiceValue]
  if (o.pickPurpose === 'run' || o.server || o.pickPurpose === 'server') return '#server'
  if (typeof value === 'number') {
    if (enumerated.has(c.choose)) return '#' + value
    return value < 0 ? '#negative' : value === 0 ? '#zero' : '#positive'
  }
  if (typeof value === 'string' && /^shuffle:[01]$/.test(value)) return value
  if (cards[value]) return '#name'
  if (typeof value === 'string' && /^[a-zA-Z][ A-Za-z0-9/-]*$/.test(value) && !/[A-Z0-9]{2}/.test(value)) return value
  return '#target'
}
globalThis.choiceTrial = (c, data, d, i) => {
  if (routeAudit) {
    checkRoutes(c, data, d)
    return i
  }
  if (trial?.hit && ++trial.steps > 2000) throw Error('Unexpected continuation')
  const shared = c.mechanic === 'ice' || c.choose === 'optional-reward' || c.choose === 'card-mode'
  if (!c.card && !shared) return i
  const source = data.p?.id ?? data.g?.effectSource?.id ?? d.focus?.id
  if (!c.card && !constructed.has(source)) return i
  const rule = c.card ? selectionKey(c) : source + '/' + selectionKey(c).replace(/^\//, '')
  if (data.g && (data.g.cardPoolVersion ?? 4) < 6) return i
  const n = occurrence++
  const option = o => classify(o, c)
  if (trial) {
    if (n !== trial.n || rule !== trial.rule || option(d.options[i]) !== trial.key) return i
    const index = d.options.findIndex(o => option(o) === trial.other)
    if (index < 0) return i
    trial.hit = true
    trial.steps = 0
    return index
  }
  reached.add(rule)
  const answers = [...new Set(d.options.map(option))]
  if (answers.length < 2) return i
  const key = option(d.options[i])
  for (const name of answers) {
    const scenario = rule + '\t' + name
    if (!offered.has(scenario)) offered.set(scenario, { rule, key: name, candidates: [], example: test.name })
    if (key === name) offered.get(scenario).candidates.push({ test, n, others: answers.filter(a => a !== key) })
  }
  return i
}
async function run(t, substitute) {
  test = t
  trial = substitute
  occurrence = 0
  try {
    await t.fn({ after, diagnostic() {} })
  } catch (error) {
    return error
  } finally {
    for (const fn of cleanup.splice(0).reverse()) await fn()
  }
}
let failed = 0
for (const t of catalogOnly ? [] : cases) {
  const e = await run(t)
  if (e) {
    console.error('baseline', t.file, t.name, String(e).slice(0, 150))
    failed++
  }
}
if (routeAudit || catalogOnly) {
  const { fixture, add, identity } = await import('../rulings/corpRulingsHelpers.ts')
  let inspected = 0
  for (const card of Object.values(cards).filter(c => c.formats.includes('unlimited'))) {
    const { side, id, type } = card
    const g = fixture()
    const actor = g[side]
    g.active = side
    g.turn = 1
    g.serial = side === 'corp' ? 1 : 2
    actor.clicks = 4
    actor.credits = 25
    const handCard = type === 'identity' ? undefined : add(g, id)
    if (!handCard) identity(g, id)
    test = { name: id }
    checkRoutes({ card: id, choose: 'action' }, { g, handCard }, g.actionMenu(side, true, true))
    inspected++
  }
  console.log(inspected, 'constructed designs checked in action menus')
  console.log({ decisions, buttons, designs: designs.size, errors: routeErrors.size, failed })
  for (const error of routeErrors) console.error(error)
  process.exit(Number(failed > 0 || routeErrors.size > 0))
}
const registered = catalog()
  .choices.filter(c => c.card)
  .map(selectionKey)
const unseen = registered.filter(k => !reached.has(k))
console.error(registered.length, 'registered card decisions')
console.error(cases.length, 'cases', failed, 'failed.', offered.size, 'branches.', unseen.length, 'unseen')
const rows = []
const locations = []
const toRestore = new Set()
const gaps = []
for (const [id, { rule, key, candidates, example }] of offered) {
  let witness
  outer: for (const candidate of candidates) {
    for (const other of candidate.others) {
      const { test, n } = candidate
      const substitute = { rule, n, key, other }
      const e = await run(test, substitute)
      if (!substitute.hit || e?.code !== 'ERR_ASSERTION' || /^(Stalled|Timed out|Unknown option)/i.test(e.message))
        continue
      // A script helper failing to find the next button proves only that
      // the menu changed. Require an assertion in the gameplay suite itself.
      const at = e.stack?.match(/(file:\/\/[^\n]+?\.ts):(\d+):\d+/)
      if (at?.[1] !== pathToFileURL(resolve(test.file)).href) continue
      locations.push([id, test.file, at[2]].join('\t'))
      toRestore.add(test)
      witness = [test.file, test.name, other]
      break outer
    }
  }
  if (!witness) gaps.push(id)
  rows.push([id, ...(witness ?? [candidates.length ? 'weak' : 'absent', example, ''])].join('\t'))
}
for (const t of toRestore) if (await run(t, {})) throw Error('Failed after restore: ' + t.name)
const output = rows.sort().join('\n') + '\n'
if (!process.argv[2]) process.stdout.write(output)
if (unseen.length) console.error('Unanswered card decisions:', unseen)
if (gaps.length) console.error('Missing outcome assertions:', gaps)
if (unseen.length || failed || gaps.length || !rows.length) process.exit(1)
const table = 'Decision\tAnswer\tSuite\tTest\tSubstituted answer\n' + output
const file = 'bench/choice-outcomes.tsv'
if (process.argv[2] === '--check' && readFileSync(file, 'utf8') !== table)
  throw Error('Review the choice witnesses with --write')
if (process.argv[2] === '--write') writeFileSync(file, table)
if (process.argv.includes('--locations')) process.stdout.write(locations.sort().join('\n') + '\n')
console.error(rows.length, 'answer substitutions broke assertions,', toRestore.size, 'restored scenarios passed')
