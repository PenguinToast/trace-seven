import { ruleIndex } from '../ruleIndex.ts'
import { cards } from '../../catalog.ts'
import { Piece, type Site } from '../api.ts'
import { EncounterRow } from '../encounterSubs.ts'
import { LiveCascadeRow, Resolution } from '../cascades.ts'
import { TurnOrder } from '../turnOrder.ts'
import { serverLabel } from '../state.ts'
import { upgradeInstallationMarks, upgradeRunFlags } from '../legacyFlags.ts'
import { verifyMatchedAbility } from '../reactions.ts'
import { installedSource } from '../resources.ts'
import {
  type Codec, type Data, type Wire, expect, record, shape, stateRecord, eventRef, cardAction, list, string, count, integer, flags, bool, side, literal, component, textOr,
} from './positionSchema.ts'

const arrow: Codec<readonly [string, string | number]> = {
  write(sub) {
    const ref = ruleIndex().subroutines.get(sub)?.ref
    expect(ref, 'printed subroutine')
    return ref
  },
  read(ref) {
    const sub = ruleIndex().subroutine(ref)
    expect(sub, 'printed subroutine')
    return sub
  },
}

const installedAction = shape({ kind: literal('ability', 'subroutine'), key: string })
const card = stateRecord({
  id: string, owner: side, zone: string, rezzed: bool, faceup: bool, installed: integer,
  counters: textOr(flags), marks: textOr(flags),
}, { server: string, host: string, uid: string, playEntry: eventRef, playAction: cardAction })
export type SavedCard = Wire<typeof card>

// A private result of native schema validation. Never take this value from
// a database field, a playback or a client. Slots follow saved key order.
export type PieceBindings = readonly [host: number, installation: number, counters: number][]

// Live pieces are named by their current handle. A pre-trash snapshot can
// outlive that same piece, retaining the previous installation's marks.
// Allocate all pieces first so a host reference can point in either direction.
export class PositionLinks {
  private keys = new Map<Piece, string>()
  private copies = new Map<string, Piece>()
  private counterOwners = new Map<Piece['counters'], string>()
  private installations = new Map<Piece['marks'], string>()
  private links = new Map<object, Data>()
  private targets = new Map<string, object>()

  bind(kind: string, id: string | number, target: object) {
    const key = kind + ':' + id
    expect(!this.targets.has(key), 'duplicate ' + kind)
    this.targets.set(key, target)
    this.links.set(target, { [kind]: id })
  }

  private target(kind: string, id: unknown) {
    expect(typeof id === 'string' || Number.isSafeInteger(id), kind)
    const value = this.targets.get(kind + ':' + id)
    expect(value && this.links.get(value)?.[kind] === id, 'missing ' + kind)
    return value
  }

  readonly piece: Codec<string> = {
    write: (p: Piece) => {
      const key = this.keys.get(p)
      if (key) return key
      expect(p.uid && Object.hasOwn(cards, p.id) && p.card === cards[p.id] && !p.card.replayOnly, 'card')
      let copy = p.uid
      for (let i = 1; this.copies.has(copy); i++) copy = p.uid + '@' + i
      this.keys.set(p, copy)
      this.copies.set(copy, p)
      if (!this.counterOwners.has(p.counters)) this.counterOwners.set(p.counters, copy)
      if (!this.installations.has(p.marks)) {
        this.installations.set(p.marks, copy)
        // A declaration can precede the snapshot that owns its installation.
        // Redirect the first occurrence, including any links to its anchor.
        const prior = this.shared.get(p.marks)
        if (prior) {
          for (const field of Object.keys(prior.saved)) if (field !== '$id') delete prior.saved[field]
          prior.saved.$installation = copy
        }
      }
      return copy
    },
    read: key => {
      const p = this.copies.get(string.read(key))
      expect(p, 'missing card')
      return p
    },
  }

  saveCards() {
    const result: Record<string, SavedCard> = Object.create(null)
    for (const [key, p] of this.copies) {
      const host = p.host && this.piece.write(p.host)
      const marks = this.installations.get(p.marks)
      const counters = this.counterOwners.get(p.counters)
      result[key] = card.write({
        id: p.id, uid: p.uid !== key ? p.uid : undefined, host, owner: p.owner, zone: p.zone, server: p.server,
        rezzed: p.rezzed, faceup: p.faceup, installed: p.installed, playEntry: p.playEntry, playAction: p.playAction,
        counters: counters === key ? p.counters : counters, marks: marks === key ? p.marks : marks,
      })
    }
    return result
  }

  // Cold native recovery has validated every wire field and resolved
  // aliases in Rust. Build only live objects here. A mark or counter bag
  // must be fresh so a mutation cannot invalidate the archived parent.
  private loadBoundCards(data: Record<string, SavedCard>, bindings: PieceBindings) {
    const keys = Object.keys(data)
    expect(keys.length === bindings.length, 'piece count')
    const slots = keys.map((key, i) => {
      const saved = data[key]
      const { id, uid, owner, zone, installed, server, rezzed, faceup } = saved
      expect(Object.hasOwn(cards, id) && !cards[id].replayOnly, 'card print')
      const [, marksAt, countersAt] = bindings[i]
      const marks = marksAt === i ? Object.assign(Object.create(null), saved.marks) : undefined
      if (marks) upgradeInstallationMarks(marks)
      const counters = countersAt === i ? Object.assign(Object.create(null), saved.counters) : undefined
      const piece = new Piece({ id, uid: uid ?? key, owner, zone, installed, server, card: cards[id], marks, counters },
        rezzed ? 'rezzed' : faceup ? 'faceup' : 'facedown')
      if (saved.playEntry) piece.playEntry = saved.playEntry
      if (saved.playAction) piece.playAction = saved.playAction
      this.copies.set(key, piece)
      return piece
    })
    for (let i = 0; i < slots.length; i++) {
      const [host, marks, counters] = bindings[i]
      const piece = slots[i]
      if (host >= 0) piece.host = slots[host]
      if (marks !== i) piece.marks = slots[marks].marks
      if (counters !== i) piece.counters = slots[counters].counters
    }
  }

  loadCards(data: Record<string, SavedCard>, bindings?: PieceBindings) {
    if (bindings) return this.loadBoundCards(data, bindings)
    record(data)
    for (const [key, value] of Object.entries(data)) {
      const { uid, host, rezzed, faceup, ...fields } = card.read(value)
      expect(key && (uid === undefined ? !key.includes('@') : key.startsWith(uid + '@')), 'piece handle')
      expect(Object.hasOwn(cards, fields.id) && !cards[fields.id].replayOnly, 'card print')
      if (typeof fields.marks !== 'string') upgradeInstallationMarks(fields.marks)
      // Old setups could store both flags. Rez already made the card public.
      this.copies.set(key, new Piece({ ...fields, uid: uid ?? key, card: cards[fields.id] },
        rezzed ? 'rezzed' : faceup ? 'faceup' : 'facedown'))
    }
    for (const [key, value] of Object.entries(data)) {
      const piece = this.copies.get(key)!
      if (value.playAction) piece.playAction = value.playAction
      if (value.playEntry) piece.playEntry = value.playEntry
      if (value.host !== undefined) piece.host = this.piece.read(value.host)
      for (const field of ['marks', 'counters'] as const) {
        const owner = value[field]
        if (typeof owner !== 'string') continue
        const linked: Piece = this.piece.read(owner)
        expect(typeof data[owner][field] !== 'string', 'cyclic ' + field)
        piece[field] = linked[field]
      }
    }
  }

  readonly marks: Codec<{ $installation: string } | Record<string, number>> = {
    write: marks => {
      if (!this.installations.has(marks)) flags.write(marks)
      return this.write(marks)
    },
    read: value => {
      const marks = this.read(value)
      flags.read(marks)
      return marks
    },
  }

  readonly server = stateRecord({ id: string, root: list(this.piece), ice: list(this.piece) })
  readonly site: Codec<string | Wire<typeof this.server>> = {
    write: (site: Site) => this.links.get(site)?.$server ?? this.server.write(site),
    read: key => {
      if (typeof key === 'string') return this.target('$server', key)
      const site = this.server.read(key)
      return { ...site, label: serverLabel(site.id) }
    },
  }

  readonly encounter = component(shape({ instruction: arrow }, {
    status: literal('broken', 'fired'), by: this.piece, settled: shape({}, { replacement: arrow, noEnd: integer }),
  }), data => new EncounterRow(data.instruction))

  // A displayed instruction can be a particular occurrence of a variable
  // arrow. Its identity is the row in its encounter, not its printed text.
  readonly instruction: Codec<{ $subroutine: Wire<typeof arrow> } | { $encounter: Data }> = {
    write: sub => sub instanceof EncounterRow
      ? { $encounter: this.write(sub) }
      : { $subroutine: arrow.write(sub) },
    read: value => {
      record(value)
      expect(Object.keys(value).length === 1, 'instruction')
      if (value.$subroutine) return arrow.read(value.$subroutine)
      const sub = this.read(value.$encounter)
      expect(sub instanceof EncounterRow, 'encounter row')
      return sub
    },
  }

  readonly orderSource = shape({ uid: string, id: string, marks: this.marks, fingerprint: string })

  // The rules layer owns the shape of each discriminated resolution. This
  // adapter translates only its embedded domain values and shared lists.
  // Unrelated temporary objects never participate in persistent identities.
  private shared = new Map<object, { saved: Data; anchor?: number }>()
  private lastAnchor = 0
  private anchors = new Map<number, Data>()
  private restored = new Map<Data, any>()

  write = (value: any): any => {
    if (value === undefined) return { $undefined: true }
    if (typeof value === 'number' && !Number.isFinite(value)) {
      expect(!Number.isNaN(value), 'number')
      return { $number: String(value) }
    }
    if (value === null || typeof value === 'number' || typeof value === 'boolean' || typeof value === 'string') return value
    expect(typeof value === 'object', 'domain value')
    const link = this.links.get(value)
    if (link) return link
    if (value.id && Object.hasOwn(cards, value.id) && cards[value.id] === value) return { $print: value.id }
    if (value.uid && value.card === cards[value.id] && value.marks) return { $piece: this.piece.write(value) }
    const installation = this.installations.get(value)
    if (installation) return { $installation: installation }
    if (ruleIndex().subroutines.has(value)) return { $subroutine: arrow.write(value) }
    if (value.slot && value.card?.uid === value.slot && Object.keys(value).every(k => ['slot', 'card', 'action'].includes(k))) {
      const { action, card } = value
      if (!action) return { $source: this.piece.write(card) }
      if (action.uid === card.uid && action.id === card.id)
        return { $source: this.piece.write(card), action: { kind: action.kind, key: action.key } }
    }
    const known = this.shared.get(value)
    if (known) {
      known.anchor ??= known.saved.$id = ++this.lastAnchor
      return { $ref: known.anchor }
    }
    const saved: Data = {}
    this.shared.set(value, { saved })
    if (Array.isArray(value)) saved.$array = value.map(this.write)
    else if (value instanceof Set) saved.$set = Array.from(value, this.write)
    else if (value instanceof Map) saved.$map = Array.from(value, ([key, v]) => [this.write(key), this.write(v)])
    else if (value instanceof EncounterRow) saved.$arrow = this.encounter.write(value)
    else if (value instanceof Resolution) {
      const { view, rows } = value as unknown as Data
      saved.$cascade = view.seq
      saved.rows = this.write(rows)
    } else if (value instanceof TurnOrder) {
      const { initial, prior, resolved, remaining } = value as unknown as Data
      saved.$order = this.write({ initial, prior, resolved, remaining })
    } else if (value instanceof LiveCascadeRow) throw Error('Unbound cascade row')
    // During opening decisions, MissionSetup holds server specs made of
    // print IDs. Only live Site objects carry a label and piece references.
    else if (value.id && typeof value.label === 'string' && value.root && value.ice) saved.$site = this.site.write(value)
    else {
      expect(value.constructor === Object || value.constructor === undefined, 'unregistered rule value')
      expect(!Object.getOwnPropertySymbols(value).length, 'rule symbol')
      for (const key of Object.keys(value).sort()) {
        checkFact(key)
        if (value[key] !== undefined) saved[key] = this.write(value[key])
      }
    }
    return saved
  }

  // We only know whether a list is shared after writing its last user.
  // Keep an anchor for those lists and store every other list directly.
  finish(row: Data) {
    for (const [key, field] of Object.entries(row)) {
      if (!field || typeof field !== 'object') continue
      if (field.$array && !field.$id) row[key] = field.$array
      this.finish(row[key])
    }
  }

  // The saved position and its active resolutions share one set of anchors.
  // A delta can add a reference before its owner.
  index(value: unknown) {
    if (!value || typeof value !== 'object') return
    if ('$id' in value) {
      const id = count.read(value.$id)
      expect(id && !this.anchors.has(id), 'ownership link')
      this.anchors.set(id, value)
    }
    for (const item of Object.values(value)) this.index(item)
  }

  read = (row: any): any => {
    if (row === null || typeof row !== 'object') return row
    if (Array.isArray(row)) return row.map(this.read)
    if (this.restored.has(row)) {
      const decoded = this.restored.get(row)
      expect(decoded !== undefined, 'cyclic progress')
      return decoded
    }
    // Only domain links can point back into an enclosing object. Shared
    // progress records may be encountered in either order, but cannot own
    // themselves. Validate each tagged value as a closed union member.
    this.restored.set(row, undefined)
    const keys = Object.keys(row)
    const tag = keys.find(key => key.startsWith('$') && key !== '$id')
    let result
    if (tag === undefined) {
      result = {} as Data
      for (const key of keys) {
        if (key === '$id') continue
        checkFact(key)
        result[key] = this.read(row[key])
      }
      // Progress can contain a suspended outer run or the initial
      // properties of a run waiting for its additional cost.
      if (result.flags) upgradeRunFlags(result)
      if ('requiresActive' in result && 'trigger' in result) {
        const { card, trigger, requiresActive, intrinsic, marks, trace } = result
        expect(card?.uid && typeof trigger === 'string' && typeof requiresActive === 'boolean', 'matched ability')
        verifyMatchedAbility({ card, trigger, requiresActive, intrinsic, marks, trace })
      }
    } else {
      const value = row[tag]
      const shared = ['$array', '$set', '$map', '$arrow', '$order', '$site', '$cascade', '$installation'].includes(tag)
      expect(keys.every(k => k === tag || shared && k === '$id' || tag === '$cascade' && k === 'rows' ||
        tag === '$source' && k === 'action'), 'reference')
      if (tag === '$array' || tag === '$set' || tag === '$map') expect(Array.isArray(value), 'collection')
      switch (tag) {
        case '$ref': {
          const owner = this.anchors.get(count.read(value))
          expect(owner, 'dangling ownership link')
          result = this.read(owner)
          break
        }
        case '$undefined':
          expect(value === true, 'undefined marker')
          this.restored.delete(row)
          return undefined
        case '$number':
          expect(value === 'Infinity' || value === '-Infinity', 'numeric limit')
          result = Number(value)
          break
        case '$print':
          expect(typeof value === 'string' && Object.hasOwn(cards, value) && !cards[value].replayOnly, 'print')
          result = cards[value]
          break
        case '$subroutine': result = arrow.read(value); break
        case '$installation': result = this.piece.read(value).marks; break
        case '$piece': result = this.piece.read(value); break
        case '$source': {
          const card = this.piece.read(value)
          result = installedSource(card)
          if (row.action !== undefined) {
            const { kind, key } = installedAction.read(row.action)
            result.action = { kind, key, id: card.id, uid: card.uid }
          }
          break
        }
        case '$arrow': result = this.encounter.read(value); break
        case '$site': result = this.site.read(value); break
        case '$array': result = value.map(this.read); break
        case '$set':
          result = new Set(value.map(this.read))
          expect(result.size === value.length, 'duplicate set entry')
          break
        case '$map': {
          result = new Map()
          for (const entry of value) {
            expect(Array.isArray(entry) && entry.length === 2, 'map entry')
            const key = this.read(entry[0])
            expect(!result.has(key), 'duplicate map entry')
            result.set(key, this.read(entry[1]))
          }
          break
        }
        case '$order': result = restoreOrder(this.read(value)); break
        case '$cascade': {
          const view = this.target('$cascadeView', value) as Resolution['view']
          const rows = this.read(row.rows)
          expect(rows instanceof Map && [...rows].every(([sub, item]) =>
            (sub instanceof EncounterRow || ruleIndex().subroutines.has(sub)) && view.rows.includes(item)), 'cascade membership')
          result = new Resolution(view.seq, view.ice as Piece, !!view.standalone)
          Object.assign(result, { view, rows })
          break
        }
        default: result = this.target(tag, value)
      }
    }
    this.restored.set(row, result)
    return result
  }
}

function restoreOrder(data: Data) {
  record(data)
  const { initial, prior, resolved, remaining } = data
  expect(Object.keys(data).every(k => ['initial', 'prior', 'resolved', 'remaining'].includes(k)), 'order')
  expect(initial instanceof Map && Array.isArray(resolved) && Array.isArray(remaining) &&
    (prior === undefined || Array.isArray(prior)), 'order history')
  const entry = shape({ uid: string, id: string, marks: flags, fingerprint: string })
  for (const [key, source] of initial) expect(key === entry.read(source).uid, 'order source')
  list(entry).read(resolved)
  if (prior) list(entry).read(prior)
  // Earlier and current turn-start plans use source IDs. In other windows
  // the references must point to matched effects, already checked on read.
  if (initial.size || remaining.every(p => typeof p === 'string')) list(string).read(remaining)
  else expect(remaining.every(p => p?.card instanceof Piece && typeof p.trigger === 'string' &&
    typeof p.requiresActive === 'boolean'), 'ordered occurrences')
  expect(new Set(remaining).size === remaining.length, 'order sequence')
  return Object.assign(new TurnOrder(), data)
}

const controls = new Set([
  'menu', 'prompt', 'question', 'options', 'choices', 'label', 'handler', 'continuation',
  'pickGroup', 'pickHint', 'declineLabel', 'effectChoices', 'splitEffects', 'splitGroupA', 'reverseGroups', 'publicPurpose', 'caption',
  'handlerId', 'stage', 'callback', 'programCounter', 'menuIndex', 'optionIndex', 'choiceIndex', 'selectedIndex',
  'consequences', 'waiting', 'cleanup', 'functionName',
])
function checkFact(key: string) {
  expect(key !== '__proto__' && key !== 'constructor' && !key.startsWith('$') && !controls.has(key) &&
    !key.endsWith('Message'), 'domain field ' + key)
}
