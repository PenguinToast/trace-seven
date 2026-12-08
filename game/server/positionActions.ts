import type { Piece } from '../engine/api.ts'
import type { ResourceSource } from '../engine/resources.ts'
import type { PositionLinks } from './positionLinks.ts'
import { type Codec, type Wire, count, either, expect, flags, integer, list, literal, shape, string, textOr } from './positionSchema.ts'

// Action repetition belongs to a physical copy and printed mode, even
// after a zone change gives that copy a different private handle. Only
// the live engine uses a JSON-encoded flag key to index this pair.
const prefix = 'ability:'
const used = 'action:' + prefix
const mode = textOr(integer)
const uses = list(shape({ copy: string, count }, { mode }))
type Identity = { copy: string; mode?: string | number }
function actionKey({ copy, mode }: Identity) {
  expect(copy, 'ability copy')
  return prefix + JSON.stringify([copy, mode])
}
function identity(key: string): Identity {
  const pair = JSON.parse(key.slice(prefix.length))
  expect(Array.isArray(pair) && pair.length === 2, 'ability identity')
  const value = { copy: string.read(pair[0]), mode: pair[1] === null ? undefined : mode.read(pair[1]) }
  expect(actionKey(value) === key, 'ability identity')
  return value
}

export const turnFlags: Codec<{ flags: Wire<typeof flags>; abilitiesUsed?: Wire<typeof uses> }> = {
  write(all) {
    const remaining = flags.write(all)
    const abilitiesUsed = []
    for (const key of Object.keys(remaining)) {
      if (!key.startsWith(used)) continue
      abilitiesUsed.push({ ...identity(key.slice('action:'.length)), count: remaining[key] })
      delete remaining[key]
    }
    return { flags: remaining, ...(abilitiesUsed.length && { abilitiesUsed: uses.write(abilitiesUsed) }) }
  },
  read(value) {
    const data = shape({ flags }, { abilitiesUsed: uses }).read(value)
    const result = data.flags
    expect(!Object.keys(result).some(key => key.startsWith(used)), 'ability flag')
    for (const entry of data.abilitiesUsed ?? []) {
      const key = 'action:' + actionKey(entry)
      expect(entry.count > 0 && !Object.hasOwn(result, key), 'action count')
      result[key] = entry.count
    }
    return result
  },
}

type Current = { kind: string; target?: Piece; source?: ResourceSource }
function original({ target, source }: Current) {
  return (typeof source === 'object' ? source.slot : undefined) ?? target?.uid ??
    (typeof source === 'object' ? source.card.uid : undefined)
}

export function currentAction({ piece }: PositionLinks) {
  // An omitted source card is the target. A public slot equal to the
  // current card handle needs only its visibility marker.
  const source = either(v => typeof v === 'string',
    literal('credit', 'remove-tag', 'advance', 'trash-resource', 'run', 'backup'),
    shape({}, { card: piece, slot: textOr(literal(true)), audience: literal('corp', 'runner', 'omni'),
      cost: literal('access', 'install', 'score', 'rez', 'expend', 'play', 'bank') }))
  const wire = shape({
    kind: literal('credit', 'draw', 'remove-tag', 'advance', 'trash-resource', 'run', 'purge', 'ability',
      'operation', 'event', 'install', 'expend'),
  }, { target: piece, source, copy: string, mode })
  const codec: Codec<Wire<typeof wire>> = {
    write(action: Current) {
      const { kind, target, source } = action
      const ability = kind.startsWith(prefix) ? identity(kind) : undefined
      return wire.write({
        kind: ability ? 'ability' : kind, target,
        source: typeof source === 'object' ? {
          ...source, card: source.card === target ? undefined : source.card,
          slot: source.slot === source.card.uid ? true : source.slot,
        } : source,
        copy: ability?.copy === original(action) ? undefined : ability?.copy, mode: ability?.mode,
      })
    },
    read(input): Current {
      const { kind, target, source, copy, mode } = wire.read(input)
      if (typeof source === 'object') {
        source.card ??= target
        expect(source.card, 'action source')
        if (source.slot === true) source.slot = source.card.uid
      }
      const action = { kind, target, source }
      if (kind === 'ability') action.kind = actionKey({ copy: copy ?? original(action), mode })
      else expect(copy === undefined && mode === undefined, 'basic action')
      return action
    },
  }
  return codec
}
