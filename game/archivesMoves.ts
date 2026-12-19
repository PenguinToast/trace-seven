import type { ArchivesOffer, ArchivesPlan } from './types.ts'
import type { Decision, Option, Piece } from './engine/api.ts'
import type { Match } from './engine/match.ts'
import { archivesOffer, deferredArchives } from './engine/access.ts'
import { positionAt } from './engine/effects.ts'
import { InvalidPick } from './engine/errors.ts'
import { def } from './engine/pieces.ts'

type Tool = ArchivesOffer['tools'][number]
type Pick = { card: Piece; quote: ArchivesOffer; tool?: Tool }

function sameTool(a: Tool, b: Tool) {
  return a.uid === b.uid && a.id === b.id && a.price === b.price && a.action === b.action &&
    a.safe === b.safe && a.replace === b.replace
}

function unchanged(quote: ArchivesOffer, current?: ArchivesOffer) {
  return current && current.safe === quote.safe && current.steal === quote.steal && current.tools.length === quote.tools.length &&
    current.tools.every(c => quote.tools.some(t => sameTool(c, t)))
}

// Check the complete instruction before taking the first step. These are
// actual action keys and physical tools from a single authenticated order.
function selection(g: Match, d: Decision, key: string, plan: ArchivesPlan): Pick[] {
  const invalid = (): never => { throw new InvalidPick('Invalid card selection') }
  if (!g.run?.flags['breaching:archives'] || !(g.run.flags.archivesShortcuts >= 3) ||
      d.side !== 'runner' || g.manualTiming('runner') || !Array.isArray(plan) || !plan.length ||
      plan.length > d.options.length || plan[0]?.key !== key) return invalid()
  const actions = new Map(d.options.map((a, i) => [g.wireKey(i), a]))
  const sources = new Set<string>()
  let price = 0, available = Infinity
  const selected: Pick[] = []
  for (const entry of plan) {
    if (!entry || Object.keys(entry).some(k => k !== 'key' && k !== 'source')) return invalid()
    const offer = actions.get(entry.key)
    if (!offer?.archives || offer.pickPurpose !== 'access') return invalid()
    actions.delete(entry.key)
    const card = g.corp.discard.find(c => c.uid === offer.card && c.id === offer.id && c.faceup)
    if (!card || !unchanged(offer.archives, archivesOffer(g, card))) return invalid()
    const tool = offer.archives.tools.find(c => c.uid === entry.source)
    if (entry.source !== undefined) {
      if (!tool || sources.has(tool.uid)) return invalid()
      sources.add(tool.uid)
      if (tool.price) {
        const source = g.activeCards('runner').find(c => c.uid === tool.uid)
        if (!source) return invalid()
        available = Math.min(available, g.money('runner', 'ability', source))
        price += tool.price
      }
    }
    selected.push({ card, quote: offer.archives, tool })
  }
  if (price > available) return invalid()
  return selected
}

const timing = (t: Tool) => t.replace ? 'beforeArchivesAccess' : 'access'

// For a trigger, match the exact printed question and both physical
// objects. For an access action, match the source and its live price.
function follow(g: Match, d: Decision, { card, quote, tool }: Pick): Option | undefined {
  const { options, focus } = d
  if (card.zone !== 'discard' || !card.faceup) return
  if (d.orderSubject === card) {
    const abilities = options.filter(o => o.trigger)
    if (!abilities.length || !abilities.every(o => quote.tools.some(t =>
      t.uid === o.card && t.id === o.id && timing(t) === o.trigger))) return
    return abilities.find(o => o.card === tool?.uid) ?? abilities[0]
  }
  if (focus && d.phase === 'choice') {
    const source = quote.tools.find(t => t.uid === focus.uid && t.id === focus.id)
    if (!source || g.resolving?.event !== timing(source)) return
    const { choice, selection } = positionAt(d)
    if (choice.card !== focus.id || choice.choose !== def(focus).declineRest?.quick?.question ||
        !('t' in selection) || selection.t !== card) return
    if (source.uid === tool?.uid) return options.find(o => o.answer === true)
    // A joint decline is valid only if no requested copy is in the group.
    return options.find(o => o.answer === false) ?? (source.id !== tool?.id
      ? options.find(o => o.mode === 'skip-card' || o.mode === 'skip-window') : undefined)
  }
  if (d.phase !== 'access' || focus !== card || !quote.safe) return
  if (quote.steal && !tool && options.length === 1 && options[0].access === 'steal' && options[0].creditCost === 0)
    return options[0]
  if (!options.every(o => o.access === 'leave' || o.access === 'ability' &&
      quote.tools.some(t => !t.replace && t.uid === o.accessUid && t.id === o.accessSource && t.price === o.creditCost))) return
  return tool ? options.find(o => o.accessUid === tool.uid) : options.find(o => o.access === 'leave')
}

// Each yield is an ordinary move, recorded and restorable on its own. The
// loop never survives an unrelated decision, even a forced Corp question.
// No instruction is installed on the match or written to the checkpoint.
export function* archivesMoves(g: Match, key: string, plan: ArchivesPlan) {
  const live = g.watchArchivesDecisions()
  const start = live()
  if (!start) throw new InvalidPick('Invalid card selection')
  const selected = selection(g, start, key, plan)
  const run = g.run!, breach = g.flags['breach:archives']
  const pile = new Map(g.corp.discard.map(c => [c, { faceup: c.faceup, marks: c.marks }]))
  const spent = new Set<string>()
  const credits = () => g.runner.credits + run.credits +
    g.activeCards('runner').reduce((n, c) => n + (c.counters.credit || 0), 0)
  let balance = credits()
  let points = g.runner.points
  const state = () => [g.runner.hand.length, g.runner.tags, g.corp.hand.length, g.corp.credits, g.corp.points]
  const initial = state()
  let budget = 200
  function current() {
    if (!budget || g.winner || g.run !== run || run.ended || g.flags['breach:archives'] !== breach ||
        !run.flags['breaching:archives'] || g.manualTiming('runner') || balance !== credits() || points !== g.runner.points ||
        state().some((n, i) => initial[i] !== n) || g.corp.discard.length !== pile.size ||
        g.corp.discard.some(c => pile.get(c)?.marks !== c.marks || pile.get(c)?.faceup !== c.faceup)) return
    const d = live()
    if (d?.side === 'runner') return d
  }
  for (const pick of selected) {
    const { card, tool } = pick
    const quote = { ...pick.quote, tools: pick.quote.tools.filter(t => !spent.has(t.uid)) }
    let d = current()
    if (!d || !unchanged(quote, archivesOffer(g, card))) return
    // A final singleton may already be at its replacement or access.
    // In that case answer only an exact match on this same target.
    const index = d.options.findIndex(o => o.card === card.uid && o.archives)
    if (index >= 0) {
      if (!unchanged(quote, d.options[index].archives)) return
      budget--
      yield { key: g.wireKey(index) }
    } else if (!tool && quote.safe && !quote.tools.length && deferredArchives(start, card)) continue
    else if (!follow(g, d, { ...pick, quote })) return
    while ((d = current())) {
      const option = follow(g, d, { ...pick, quote })
      if (!option) break
      if (!unchanged(quote, archivesOffer(g, card))) return
      budget--
      yield { key: g.wireKey(d.options.indexOf(option)) }
      if (option.access === 'steal') {
        if (!g.runner.scored.includes(card)) return
        points = g.runner.points
        pile.delete(card)
        break
      }
      if (tool && (option.answer || option.access === 'ability')) {
        if (tool.action === 'host' ? card.host?.uid !== tool.uid : !card.marks.removed) return
        spent.add(tool.uid)
        pile.delete(card)
        balance -= tool.price
        break
      }
    }
    if (tool ? !tool.safe || !spent.has(tool.uid) : !quote.safe) return
  }
}
