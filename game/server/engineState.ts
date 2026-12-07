import { createHash } from 'node:crypto'
import { cards } from '../catalog.ts'
import { Match as Game } from '../engine.ts'
import { registry } from '../engine/api.ts'
import { bounce, click, end, expel, lockAccess, selfTrash, trashNonSpecialist } from '../engine/cards/shared/ice.ts'
import type { Board } from '../engine/playbackDelta.ts'
import type { Viewer } from '../engine/projection.ts'
import { serverLabel } from '../engine/state.ts'
import { restoreView } from '../engine/recordedMessages.ts'
import { restoreQuestion } from '../engine/effects.ts'
import { EncounterRow, subroutineDefinitions } from '../engine/encounterSubs.ts'
import { Cascades, Resolution, LiveCascadeRow } from '../engine/cascades.ts'
import { installedSource, Resources } from '../engine/resources.ts'
import { Payments } from '../engine/payments.ts'
import { Transcript, History } from '../engine/transcript.ts'
import { TurnOrder } from '../engine/turnOrder.ts'
import { Mission } from '../engine/mission.ts'
import { Objective } from '../engine/puzzle.ts'
import { HeistRules } from '../heist/rules.ts'
import { Effects } from '../heist/effects.ts'
import { thunderboltSub } from '../engine/cards/liberation/identity.ts'
import { stickAndPokeSub } from '../engine/cards/vantage_point/resource.ts'
import type { Match } from './model.ts'
import { loadResolution, saveResolution, type ResolutionState } from './obligations.ts'

// Private fields complement the audience-tagged board. Links preserve object
// identity (notably installed card marks), even through nested interruptions.
// Catalog prints, the public balance fields and the rolling transcripts have
// a single source. Piles reference copies; drawing a card moves only its ID.
type Boards = Partial<Record<Viewer, Board>>
type Row = Record<string, any>
export type EngineImage = { schema: 1; deal: string; root: Row; pieces: Record<string, Row>; resolution: ResolutionState }

// These facts were formerly local to an executing rule. Include them in
// cold round-trip checks even when the legacy digest cannot see them.
export function outstandingRules({ root, resolution }: EngineImage) {
  return { resolution, currentAction: root.currentAction, responseBaseline: root.responseBaseline }
}

// Stable names in the on-disk schema, independent of file paths and class names.
const components = {
  encounterRow: EncounterRow, cascadeRow: LiveCascadeRow,
  match: Game, cascades: Cascades, resolution: Resolution, resources: Resources,
  payments: Payments, transcript: Transcript, history: History, order: TurnOrder,
  mission: Mission, puzzle: Objective, heist: HeistRules, heistEffects: Effects,
}
const types = new Map(Object.entries(components))
const names = new Map<Function, string>(Object.entries(components).map(([name, ctor]) => [ctor, name]))

const transient = new Set(['resolving','effectSide','effectSource','firingIce','windowDepth','program','current','answers','seed','lists','route','order','reissued','transitions','responsePlayed','selectedBreak'])
const balances = { corp: ['credits','clicks','points','badPub'], runner: ['credits','clicks','points','tags'] } as const
const hidden = new Set(['logMessages', 'events', 'count', 'previous', 'fatal'])
// Rule state references physical cards and rules. All text and interactive
// controls are rebuilt; the playback track owns any historical messages.
const controls = new Set([
  'menu', 'prompt', 'question', 'options', 'choices', 'label', 'handler', 'continuation',
  'pickGroup', 'pickHint', 'declineLabel', 'effectChoices', 'publicPurpose', 'caption',
])
function site(row: Row) {
  return row.id === 'new' || (typeof row.id === 'string' && 'ice' in row && 'root' in row)
}
function checkField(key: string) {
  if (controls.has(key) || key.endsWith('Message')) throw Error('Presentation in saved rules: ' + key)
}
const className = (o: object) => names.get(Object.getPrototypeOf(o)?.constructor)

// Printed rules are shared objects. Some effects explicitly check that
// an installed card still has the same breaker definition after paying.
// Reconstructing an equal copy would silently invalidate the second break.
const definitions = new Map<string, object>()
const definitionKeys = new WeakMap<object, string>()
function rememberDefinition(key: string, def: unknown) {
  if (!def || (typeof def !== 'object' && typeof def !== 'function') || definitionKeys.has(def)) return
  definitions.set(key, def)
  definitionKeys.set(def, key)
  for (const [field, child] of Object.entries(def)) rememberDefinition(key + '/' + field, child)
}
// Shared consequences have identities of their own. Adding or removing
// the first card to print "End the run" must not retarget another card.
for (const [id, rule] of Object.entries({ bounce, click, end, expel, lockAccess, selfTrash, trashNonSpecialist }))
  rememberDefinition('ice/' + id, rule)
rememberDefinition('thunderbolt/granted', thunderboltSub)
rememberDefinition('stick-and-poke/granted', stickAndPokeSub)
for (const [id, sub] of subroutineDefinitions()) rememberDefinition('sub/' + id, sub)
for (const [id, definition] of Object.entries(registry)) rememberDefinition(id, definition)

export function captureEngine(game: Game, boards: Boards): EngineImage {
  if (!(game instanceof Game)) throw Error('The live match does not use resumable rules')
  const pieces: Record<string, Row> = Object.create(null)
  // Seat-visible pile order is already present in the recorded facts.
  // Only link exact matches, since old builds may have projected a pile
  // differently. Private pieces retain their counters and shared identity.
  const piles = new Map<object, [string, string]>()
  for (const side of ['corp', 'runner'] as const) {
    const player = boards[side]?.[side] as Row
    for (const zone of ['hand', 'discard', 'scored'] as const) {
      const pile = game[side][zone]
      const faces = player[zone]
      if (faces?.length === pile.length && pile.every((p, i) => p.uid === faces[i].uid))
        piles.set(pile, [side, zone])
    }
  }
  const refs = new Map<object,Row>()
  let serial = 0
  function encode(value: any): any {
    if (value === undefined) return { $undefined: 1 }
    if (typeof value === 'number' && !Number.isFinite(value)) return { $number: String(value) }
    if (typeof value === 'symbol' || typeof value === 'bigint') throw Error('Invalid rule value')
    if (value === null || typeof value !== 'object' && typeof value !== 'function') return value
    if (value.id && cards[value.id] === value) return { $print: value.id }
    const definition = definitionKeys.get(value)
    if (definition) return { $rule: definition }
    const earlier = refs.get(value)
    // Reactions may keep an independent, pre-trash copy of a card with
    // the very same uid. Such snapshots have distinct marks and lifetimes.
    const piece = value.uid && value.marks && value.card && value.card === cards[value.id] &&
      pieces[value.uid] === earlier
    if (earlier) return piece ? { $piece: value.uid } : { $ref: earlier.$id ??= ++serial }
    const row: Row = {}
    refs.set(value, row)
    if (piece) {
      pieces[value.uid] = row
    }
    if (Array.isArray(value)) {
      const items = Array.from(value, encode)
      const pile = piles.get(value)
      if (pile && items.every(item => item?.$piece)) row.$pile = pile
      else row.$array = items
      return row
    }
    if (value instanceof Map) {
      row.$map = Array.from(value, ([k,v]) => [encode(k),encode(v)])
      return row
    }
    if (value instanceof Set) {
      row.$set = Array.from(value,encode)
      return row
    }
    const type = className(value)
    if (typeof value === 'function') throw Error('A pending effect captured a callback: ' + value.name)
    if (type) row.$type = type
    else if (!Object.getPrototypeOf(value)) row.$dict = true
    else if (Object.getPrototypeOf(value) !== Object.prototype)
      throw Error('Unregistered rule state ' + value.constructor?.name)
    const player = value === game.corp ? 'corp' : value === game.runner ? 'runner' : undefined
    const history = type === 'history' && boards[value.viewer as Viewer]
    // A delta may add fields in a different order from the original live
    // object. Stable traversal gives shared objects the same reference IDs.
    for (const key of Object.keys(value).sort()) {
      if (value[key] === undefined || (value === game && transient.has(key)) ||
          (key === 'current' && (type === 'resources' || type === 'cascades')) ||
          (piece && (key === 'card' || key === 'uid')) ||
          (player && (balances[player] as readonly string[]).includes(key)) ||
          (history && hidden.has(key))) continue
      if (key.startsWith('$') || key === '__proto__') throw Error('Reserved rule field ' + key)
      if (key === 'label' && site(value) && value.label === serverLabel(value.id)) continue
      checkField(key)
      row[key] = encode(value[key])
    }
    if (Object.getOwnPropertySymbols(value).length) throw Error('Unregistered rule symbol')
    if (typeof value.key === 'string' && Object.keys(value).every(k => k === 'key' || k === 'args'))
      throw Error('Localized message in saved rules: ' + value.key)
    // The public installation and its current copy share a handle until
    // the card moves. A rotated handle still needs the original public slot.
    if (row.slot && row.slot === row.card?.$piece) {
      row.$source = row.slot
      delete row.slot
      delete row.card
    }
    return piece ? { $piece: value.uid } : row
  }
  const root = encode(game)
  const resolution = saveResolution(game, encode)
  return { schema: 1, deal: game.dealFingerprint(), root, pieces, resolution }
}

export function restoreEngine(image: EngineImage, boards: Boards, match: Match): Game {
  if (image.schema !== 1) throw Error('Unsupported rule state')
  // Index references independently of object key order. Allocate a shell
  // before following any links, including cards hosted on other cards.
  const objects = new Map<Row,any>()
  const ids = new Map<number,Row>()
  function index(value: any) {
    if (!value || typeof value !== 'object') return
    if (value.$id) ids.set(value.$id,value)
    for (const item of Object.values(value)) index(item)
  }
  index(image)
  const work: (() => void)[] = []
  function read(row: any, obligation = false): any {
    if (row === null || typeof row !== 'object') return row
    if (objects.has(row)) return objects.get(row)
    if (row.$undefined) return undefined
    if (row.$number) return Number(row.$number)
    if (row.$print) {
      if (!Object.hasOwn(cards, row.$print)) throw Error('Unknown print in saved match')
      return cards[row.$print]
    }
    if (row.$rule) {
      const rule = definitions.get(row.$rule)
      if (!rule) throw Error('Missing card definition ' + row.$rule)
      return rule
    }
    if (row.$ref) {
      if (!ids.has(row.$ref)) throw Error('Dangling rule state reference')
      return read(ids.get(row.$ref))
    }
    if (row.$piece) {
      if (!Object.hasOwn(image.pieces, row.$piece)) throw Error('Missing card in saved match')
      return read(image.pieces[row.$piece])
    }
    let value: any
    if (row.$source) value = installedSource(read({ $piece: row.$source }), row.$source)
    else if (row.$array || row.$pile) value = []
    else if (row.$set) value = new Set()
    else if (row.$map) value = new Map()
    else if (row.$type) {
      const ctor = types.get(row.$type)
      if (!ctor) throw Error('Unknown rule type ' + row.$type)
      value = Object.create(ctor.prototype)
    } else value = row.$dict ? Object.create(null) : {}
    objects.set(row,value)
    work.push(() => {
      if (row.$pile) {
        const [side, zone] = row.$pile
        const player = boards[side as Viewer]?.[side] as Row
        for (const { uid } of player[zone]) value.push(read({ $piece: uid }))
        return
      }
      if (row.$array) { for (const item of row.$array) value.push(read(item)); return }
      if (row.$set) { for (const item of row.$set) value.add(read(item)); return }
      if (row.$map) { for (const [k,v] of row.$map) value.set(read(k),read(v)); return }
      for (const key of Object.keys(row)) {
        if (key === '__proto__') throw Error('Invalid rule state')
        if (obligation && (key === 'rule' || key === 'acting')) continue
        if (!key.startsWith('$')) {
          checkField(key)
          value[key] = read(row[key])
        }
      }
      if (site(row)) value.label = serverLabel(row.id)
      if (row.$type === 'history' && boards[value.viewer as Viewer]) {
        const board = restoreView({ ...structuredClone(boards[value.viewer as Viewer]), actions: [] })
        value.logMessages = board.logMessages
        value.events = board.events ?? []
        value.count = value.previous = board.logCount
        value.fatal = board.flatline
      }
    })
    return value
  }
  const game = read(image.root)
  if (!(game instanceof Game)) throw Error('Invalid rule state root')
  for (const [uid,row] of Object.entries(image.pieces)) {
    const piece = read(row)
    piece.uid = uid
    piece.card = cards[row.id]
    if (!piece.card) throw Error('Unknown card in saved match')
  }
  const resume = loadResolution(game, image.resolution, read)
  for (const load of work) load()
  for (const side of ['corp','runner'] as const) {
    const player = boards[side]?.[side] as Row
    for (const key of balances[side]) (game[side] as Row)[key] = player[key]
  }
  const live = game as unknown as Row
  live.seed = match.seed
  live.lists = {
    corp: Object.freeze({ ...match.seats.corp.deck!.cards }),
    runner: Object.freeze({ ...match.seats.runner.deck!.cards }),
  }
  if (image.deal !== game.dealFingerprint()) throw Error('Saved deal does not match the position')
  live.answers = createHash('sha256')
  live.transitions = 0
  live.responsePlayed = false
  live.spectators = !!match.room && !!match.spectators
  if (!live.spectators) game.transcript.closeSpectators()
  const pending = resume()
  game.restoreActivities(pending)
  live.current = restoreQuestion(pending)
  if (!live.current.options.length) throw Error('No pending rule question')
  return game
}
