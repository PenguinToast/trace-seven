// Inspect live pauses before a fixture answers or abandons them. Substitute
// answers separately, at the live and restored decision boundaries.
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
      ['const index = yield decision', 'globalThis.checkPause?.(positionAt(decision))\n    const index = yield decision'],
      [
        'return yield* answer(data, offer.take(index, decision))',
        `const i = globalThis.choiceTrial(choice, data, decision, index)
        if (i === "omit effect") return
        if (i === "start forbidden run") return yield* answer(data, data.g.servers.find(s => s.id === "hq"))
        return yield* answer(data, offer.take(i, decision))`,
      ],
      [
        'const value = answers.get(decision)!(index, decision)\n    let play = question(choice).answer(selection, value)',
        `const i = globalThis.choiceTrial(choice, selection, decision, index)
        let play = i === "omit effect" ? (function*(){})() :
          question(choice).answer(selection, i === "start forbidden run" ?
            selection.g.servers.find(s => s.id === "hq") : answers.get(decision)!(i, decision))`,
      ],
    ]) {
      if (source.split(old).length !== 2) throw Error('Decision boundary changed: ' + old)
      source = source.replace(old, replacement)
    }
    return { shortCircuit: true, format: 'module-typescript', source }
  },
})
const { answerCategory } = await import('./answerCategories.mjs')
const { cards, cardLegality, rebootIds } = await import('../../catalog.ts')
const { chosenFormat } = await import('../../ruleChoice.ts')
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
if (routeAudit) await import('../ui/amountChoices.test.ts')
const catalogOnly = process.argv.includes('--catalog')
const { privateBoard } = await import('../../server/model.ts')
const { routes } = await import('./interactionRoutes.mjs')
const { amountOffers } = await import('../../ui/table/amountOffers.ts')
const { isVisible } = await import('../../engine/projection.ts')
const { choiceValue } = await import('../../engine/api.ts')
const { semanticIds } = await import('../../engine/choices.ts')
const routeErrors = new Set()
const { checkPause } = await import('./pause.ts')
let pauses = 0, edges = 0
if (routeAudit) globalThis.checkPause = position => {
  const { choice, active } = position
  if (!active.length) return
  try {
    checkPause(position)
    pauses++
    edges += active.length
  } catch (error) {
    routeErrors.add([test.name, selectionKey(choice), error.message].join('\t'))
  }
}
const amountPolicies = new Map(routeAudit ? readFileSync('bench/amount-pickers.tsv', 'utf8').trim().split('\n')
  .slice(1).map(row => row.split('\t').slice(0, 2)) : [])
const amountMenus = new Set()
let decisions = 0,
  buttons = 0
const designs = new Set()
const unlimited = new Set(
  Object.values(cards)
    .filter(c => c.formats.includes('unlimited'))
    .map(c => c.id),
)
const reboot = chosenFormat({ current: 'reboot' })
const routed = new Set([...unlimited, ...[...rebootIds].filter(id => cardLegality(cards[id], reboot) === 'legal')])
const hasCardDecisions = id => unlimited.has(id) || rebootIds.has(id)
function checkRoutes(c, data, d) {
  const g = data.g ?? data.reactions?.g ?? data.breach?.g ?? data.trigger?.g
  if (!g?.project || g.cardPoolVersion < 6) return
  const old = g.current
  try {
    semanticIds(d)
    // Numbering identical buttons distinguishes the inputs but cannot tell
    // the Runner which *public* Corp card the button means.
    if (g.cardPoolVersion >= 7 && d.side === 'runner' && d.phase === 'choice') {
      const publicCards = new Map([...g.corp.discard, ...g.installed('corp')]
        .filter(p => isVisible('runner', p)).map(p => [p.uid, p]))
      for (const o of d.options) {
        const p = publicCards.get(o[choiceValue])
        if (p && !o.id && !o.card && o.label === g.hiddenName(p))
          throw Error('Public target labeled as hidden: ' + p.id)
      }
    }
    g.current = d
    const v = privateBoard(g.project(d.side, false), d.side)
    const id = c.card ?? data.p?.id ?? d.focus?.id
    const amounts = amountOffers(v, v.actions)
    if (amounts && routed.has(id)) {
      // The install discount focuses the installed card, not the operation.
      const source = c.choose === 'divide-install-discount' ? g.effectSource?.id : id
      const key = source + '/' + (c.mechanic === 'ice' ? '@ice/' : '') + c.choose
      const policy = amountPolicies.get(key)
      const preferred = amounts.options.filter(o => o.action.amountOffer?.preferred)
      const actual = !amounts.initial ? 'blank' : preferred.length ? 'preferred' : 'generic'
      if (preferred.length > 1 || preferred.length && preferred[0].action.key !== amounts.initial ||
          policy !== actual && !(policy === 'context' && actual !== 'blank'))
        throw Error('Review amount picker ' + key + ' (' + actual + ')')
      if (policy !== 'context' || actual === 'preferred') amountMenus.add(key)
    }
    for (const [a] of routes(v)) {
      if (routed.has(a.id)) designs.add(a.id)
      buttons++
    }
    decisions++
    if (routed.has(id)) designs.add(id)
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
  selectors = new Map(),
  reached = new Map()
let test, occurrence, trial
globalThis.choiceTrial = (c, data, d, i) => {
  if (routeAudit) {
    checkRoutes(c, data, d)
    return i
  }
  if (trial?.hit && ++trial.steps > 2000) throw Error('Unexpected continuation')
  const shared = c.mechanic === 'ice' || c.choose === 'optional-reward' || c.choose === 'card-mode'
  if (!c.card && !shared) return i
  // Include registered card decisions from both pools. Shared mechanics
  // keep their existing per-source Unlimited witnesses.
  const source = c.card ?? data.p?.id ?? data.g?.effectSource?.id ?? d.focus?.id
  if (!(c.card ? hasCardDecisions(source) : unlimited.has(source))) return i
  const rule = c.card ? selectionKey(c) : source + '/' + selectionKey(c).replace(/^\//, '')
  if (data.g && data.g.cardPoolVersion < 6) return i
  const n = occurrence++
  const option = o => answerCategory(rule, o, data, d, c)
  if (trial) {
    if (n !== trial.n || rule !== trial.rule || option(d.options[i]) !== trial.key) return i
    const { other } = trial
    const forced = other === 'omit effect' || other === 'start forbidden run'
    if (forced && d.options.length !== 1) return i
    const index = forced ? other : typeof other === 'number'
      ? (i + other) % d.options.length
      : d.options.findIndex(o => option(o) === other)
    if (!forced && (index === i || index < 0)) return i
    trial.hit = true
    trial.steps = 0
    return index
  }
  const answers = [...new Set(d.options.map(option))]
  const key = option(d.options[i])
  if (!reached.has(rule)) reached.set(rule, new Set())
  reached.get(rule).add(key)
  if (answers.length < 2) {
    const id = rule + '\t' + key
    if (!selectors.has(id)) selectors.set(id, { rule, key, candidates: [], example: test.name })
    // Many titles in a public naming menu share one purpose. Probe nearby
    // legal targets; the persisted evidence never identifies a private copy.
    const others = Array.from({ length: Math.min(8, d.options.length - 1) }, (_, j) => j + 1)
    selectors.get(id).candidates.push({ test, n, others })
    return i
  }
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
  for (const id of routed) {
    const { side, type } = cards[id]
    const g = fixture()
    if (rebootIds.has(id)) Object.defineProperty(g, 'publicFormat', { value: reboot })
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
  console.log(inspected, 'Unlimited and Reboot designs checked in action menus')
  if (routeAudit) {
    console.log(pauses, 'paused decisions checked across', edges, 'interruptions')
    for (const key of amountPolicies.keys())
      if (!amountMenus.has(key)) routeErrors.add('No gameplay example of the starting amount for ' + key)
    console.log(amountMenus.size, 'amount picker policies exercised')
  }
  console.log({ decisions, buttons, designs: designs.size, errors: routeErrors.size, failed })
  for (const error of routeErrors) console.error(error)
  process.exit(Number(failed > 0 || routeErrors.size > 0))
}
const registered = catalog()
  .choices.filter(c => hasCardDecisions(c.card))
  .map(selectionKey)
const unseen = registered.filter(k => !reached.has(k))
// Independent of the generated witness table. In particular, a disappearing
// decline must not turn a two-answer question into an untested selector when
// someone regenerates the table. Keep mandatory selectors in this list too.
const inventory = 'Decision\tRequired answers\n' + [...reached].map(([rule, keys]) =>
  rule + '\t' + [...keys].sort().join(' | '),
).sort().join('\n') + '\n'
if (process.argv[2] === '--inventory') {
  process.stdout.write(inventory)
  process.exitCode = Number(unseen.length > 0 || failed > 0)
}
if (['--write', '--check'].includes(process.argv[2]) &&
    readFileSync('bench/required-answers.tsv', 'utf8') !== inventory)
  throw Error('Review the required answers against the printed instructions. Compare --inventory to bench/required-answers.tsv.')
console.error(registered.length, 'registered card decisions')
console.error(cases.length, 'cases', failed, 'failed.', offered.size, 'branches.', unseen.length, 'unseen')
const rows = []
const locations = []
const toRestore = new Set()
const gaps = []
for (const [id, data] of selectors) {
  if (offered.has(id)) continue
  // Require an actual substitution whenever any scenario offers another
  // target. A successful omission with a lone target cannot stand in for it.
  const multiple = data.candidates.filter(c => c.others.length)
  // When Bravado has no legal destination the effect is already empty.
  // Detect the opposite mistake: falling back to an unprotected HQ.
  const probe = id === 'bravado/run-server\tskip' ? 'start forbidden run' : 'omit effect'
  data.candidates = multiple.length ? multiple : data.candidates.map(c => ({ ...c, others: [probe] }))
  offered.set(id, data)
}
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
      witness = [test.file, test.name, typeof other === 'number' ? 'other target' : other]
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
const table = 'Decision\tAnswer\tSuite\tTest\tChanged answer or effect\n' + output
const file = 'bench/choice-outcomes.tsv'
if (process.argv[2] === '--check' && readFileSync(file, 'utf8') !== table)
  throw Error('Review the choice witnesses with --write')
if (process.argv[2] === '--write') writeFileSync(file, table)
if (process.argv.includes('--locations')) process.stdout.write(locations.sort().join('\n') + '\n')
console.error(rows.length, 'choice changes broke assertions,', toRestore.size, 'restored scenarios passed')
