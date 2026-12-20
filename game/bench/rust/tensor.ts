/** The reference for the reduced, manual-timing policy input in src/tensor.rs.
 * Start from the live acting projection. Privileged oracle data is never used. */
import { cards } from '../../catalog.ts'
import type { Match } from '../../engine.ts'
import { coversEvents, eventsSince } from '../../engine/eventWindow.ts'
import type { Action, Face, View } from '../../types.ts'
import { dimensions, encode } from '../neural/encode2.ts'
import { enrich } from './live.ts'
import { captions } from './captions.ts'
import { corpText } from './corp_text.ts'

const ids = new Map(Object.keys(cards).sort().map((id, i) => [id, i + 1]))
export const COMPACT_PROFILE = 'manual-compact-2'
export const LIVE_PROFILE = 'manual-compact-3'
export const SUB_PROFILE = 'manual-compact-4'
export const TEXT_PROFILE = 'manual-compact-5'
export const HISTORY_PROFILE = 'manual-compact-6'
export const CORP_PROFILE = 'manual-compact-7'
export const ACCESS_PROFILE = 'manual-compact-8'
export const CURRENT_PROFILE = 'manual-compact-9'
export const STRUCTURED_PROFILE = 'manual-compact-10'
export const CHOICE_PROFILE = 'manual-compact-11'
export const POLICY_MAGIC = 0x37545003
// Long manual games can repeatedly access an entire Archives. Match the
// transport and audit limits in src/policy.rs and neural/native_audit.py.
export const POLICY_LIMIT = 24_000

export type PolicyProfile = {
  forced_passes?: boolean
  live_ice?: boolean
  subroutines?: boolean
  captions?: boolean
  run_history?: boolean
  corp_text?: boolean
  access_links?: boolean
  current_links?: boolean
  structured_runs?: boolean
  linked_choices?: boolean
}

export function validProfile(p: PolicyProfile) {
  const flags = [p.forced_passes, p.live_ice, p.subroutines, p.captions, p.run_history, p.corp_text, p.access_links,
    p.current_links, p.structured_runs, p.linked_choices]
  return flags.every(x => x === undefined || typeof x === 'boolean') &&
    (!p.subroutines || p.live_ice === true) && (!p.captions || p.subroutines === true) &&
    (!p.run_history || p.captions === true) && (!p.corp_text || p.run_history === true) &&
    (!p.access_links || (p.run_history === true && !p.corp_text)) && (!p.current_links || p.access_links === true) &&
    (!p.structured_runs || (p.current_links === true && p.forced_passes === true)) &&
    (!p.linked_choices || (p.current_links === true && p.forced_passes === true && !p.structured_runs))
}

export function policyMagic(p: PolicyProfile) {
  if (!validProfile(p)) throw Error('Invalid observation profile')
  return POLICY_MAGIC + 4 * (Number(!!p.live_ice) + Number(!!p.subroutines) + Number(!!p.captions) +
    Number(!!p.run_history) + Number(!!p.corp_text) + 2 * Number(!!p.access_links) +
    Number(!!p.current_links) + Number(!!p.structured_runs) + 2 * Number(!!p.linked_choices)) + Number(!!p.forced_passes)
}

export function forcedPasses(game: Match, steps: number, useHeadlessKey = false, history?: RunHistory) {
  let passes = 0
  while (!game.winner) {
    if (steps + passes >= POLICY_LIMIT) throw Error('Incomplete manual game')
    const side = game.actingSeat
    let key = useHeadlessKey ? game.soleContinueKey(side) : undefined
    if (key === undefined) {
      const view = game.project(side)
      if (view.actions.length !== 1 || view.actions[0].kind !== 'continue') return { passes, view }
      key = view.actions[0].key
    }
    game.apply(side, key)
    history?.afterStep(game)
    passes++
  }
  return { passes, view: undefined }
}

// Copy just the fields the encoders consume. A spread would also evaluate
// lazy prompts and logs. Only compact 10 needs the seat's event cursor.
function policyView(v: View, decklist: View['decklist'], focus?: Face, eventCount?: number): View {
  return {
    side: v.side, decision: v.decision, active: v.active, phase: v.phase, turn: v.turn, window: v.window,
    corp: v.corp, runner: v.runner, rig: v.rig, servers: v.servers, actions: v.actions, decklist, focus,
    run: v.run, runSource: v.runSource, accessing: v.accessing, incomingDamage: v.incomingDamage,
    funding: v.funding, psiBid: v.psiBid, traceBid: v.traceBid, eventCount,
    successfulRun: v.successfulRun, centralRuns: v.centralRuns, choices: v.choices, pickProgress: v.pickProgress,
    effectChoices: v.effectChoices, earlyChoice: v.earlyChoice, movementChoice: v.movementChoice, reaction: v.reaction,
    log: [],
  }
}

export function compact(v: View, opponent: Readonly<Record<string, number>>, previous?: readonly number[],
  destinations?: number[]) {
  const input = v.focus === undefined ? v : policyView(v, v.decklist)
  return reduce(v, encode(input, opponent, {}, previous), previous, destinations)
}

function reduce(v: View, { state, board, actions }: ReturnType<typeof encode>, previous?: readonly number[],
  destinations?: number[]) {
  // Exclude prompt text, inferred history, extra facts and previews. Keep
  // identities and ordered face rows, including the two registered lists.
  state.fill(0, 28, 38)
  state.fill(0, 40)
  const faces = board.filter(row => row[1] <= 17)
  for (const row of faces) {
    if (row[1] === 14) {
      row.fill(0, 15, 22)
      row.fill(0, 27)
    } else {
      row.fill(0, 11, row[1] === 17 ? 20 : 21)
      row[22] = 0
      row.fill(0, 26)
    }
  }
  let access = 0
  if (v.accessing?.id) {
    const row = Array<number>(32).fill(0)
    row[0] = ids.get(v.accessing.id)!
    row[1] = 18
    row[4] = row[15] = 1
    access = faces.push(row)
  }
  for (const row of board) if (row[1] === 22) {
    row[17] = previous?.[21] ?? 0
    faces.push(row)
  }
  actions.forEach((row, i) => {
    const a = v.actions[i]
    // Save just v2's resolved address before dropping indirect links. A
    // higher-priority target can also name a detached focus omitted above.
    if (destinations && !row[4] && (a.kind === 'play' || a.kind === 'ability') && a.runTargets?.length === 1 &&
        !a.target && !a.triggerSubject && !a.breakQuote && a.subIndex === undefined && !a.breakCount &&
        (!a.dynamic || a.dynamic === 'resource-action')) {
      const site = faces[row[3] - 1]
      if (site?.[1] === 14 && v.servers[site[2] - 1]?.id === a.runTargets[0]) destinations[i] = row[3]
    }
    if (a.access && access) {
      row[0] = faces[access - 1][0]
      row[2] = access
    }
    // Keep the card and destination references. Subroutine and payment
    // previews differ across engines, so discard indirect pointers to them.
    row[3] = row[4] > 0 ? faces.findIndex(b => b[1] === 14 && b[2] === row[4]) + 1 : 0
    const target = faces[(row[3] || row[2]) - 1]
    row[24] = target?.[2] ?? 0
    row[25] = target?.[3] ?? 0
    row[7] = row[10] = row[11] = 0
    row.fill(0, 17, 20)
    row[21] = 0
    row.fill(0, 26)
    // A language-independent discriminator for modes that share a card.
    let code = 0
    const mode = typeof a.mode === 'string' ? a.mode : a.abilityMode ?? a.trigger
    for (const c of mode ?? '') code = Math.imul(code, 31) + c.charCodeAt(0)
    row[22] = (code & 63) - 32
    row[23] = ((code >>> 6) & 63) - 32
    // Printed alternatives such as Muse's three search zones have no
    // mode/answer. Use their order within otherwise identical public choices.
    // Never use the label, action key, internal value or a searched card slot.
    if (a.kind === 'choice') {
      for (let j = i - 1; j >= 0; j--) {
        const prior = actions[j]
        if (v.actions[j].kind !== 'choice' || !row.every((n, k) => k === 21 || prior[k] === n)) continue
        if (!prior[21]) prior[21] = 1
        row[21] = prior[21] + 1
        break
      }
    }
  })
  return { state, board: faces, actions }
}

/** One per game. Root ages advance only at encoded Runner decisions.
 * The handles match public observations and never become features. */
export class RunHistory {
  private turn?: number
  private target?: string
  private runs = new Map<string, number>()
  private reached = new Set<string>()
  private roots = new Map<string, number>()
  private eventCount = 0
  readonly structured: boolean

  constructor(structured = false) {
    this.structured = structured
  }

  /** The Runner's seat history for a compact 9 hypothetical position.
   * The sampled board uses fresh handles. Only carry visible locations
   * across the initial reconstruction, before applying either move. */
  branch(live: View, sampled: View): RunHistory {
    if (this.structured || live.side !== sampled.side || live.turn !== sampled.turn)
      throw Error('Incompatible compact search history')
    const copy = new RunHistory()
    // A simulated Runner cannot inherit the real opponent's memory.
    if (live.side !== 'runner') return copy
    copy.turn = this.turn
    copy.target = this.target
    copy.runs = new Map(this.runs)
    copy.reached = new Set(this.reached)
    for (const site of sampled.servers) {
      const source = live.servers.find(s => s.id === site.id)
      if (!source || source.root.length !== site.root.length) throw Error('Changed sampled server')
      site.root.forEach((f, i) => {
        const turn = this.roots.get(source.root[i].uid)
        if (turn !== undefined) copy.roots.set(f.uid, turn)
      })
    }
    return copy
  }

  // Compact 10 consumes the Runner's typed stream even when the Corp
  // acts or a sole Continue skips inference. Keep only the aggregates.
  afterStep(game: { transcript: Pick<Match['transcript'], 'eventWindow'> }) {
    if (!this.structured) return
    const window = game.transcript.eventWindow('runner')
    const cursor = { eventCount: this.eventCount }
    if (window.eventCount === undefined || !coversEvents(window, cursor))
      throw Error('Incomplete Runner event history')
    for (const e of eventsSince(window, cursor)) {
      if (e.kind === 'turn' && e.side === 'corp') {
        this.runs.clear()
        this.reached.clear()
      } else if (e.kind === 'run' && e.start) {
        // A redirect can change the outcome server without a second start.
        const site = e.start.server
        this.runs.set(site, (this.runs.get(site) ?? 0) + 1)
      } else if (e.kind === 'successfulRun') {
        if (e.outcome?.kind !== 'success') throw Error('Missing successful run outcome')
        this.reached.add(e.outcome.server)
      }
    }
    this.eventCount = window.eventCount
  }

  observe(v: View, { state, board }: ReturnType<typeof compact>) {
    if (v.side !== 'runner') return
    if (this.structured) {
      if (this.eventCount !== v.eventCount) throw Error('Stale Runner event history')
    } else {
      if (this.turn !== v.turn) {
        this.turn = v.turn
        this.target = undefined
        this.runs.clear()
        this.reached.clear()
      }
      const target = v.run?.server
      if (target !== undefined) {
        if (target !== this.target) this.runs.set(target, (this.runs.get(target) ?? 0) + 1)
        if (v.run?.phase === 'success' || v.run?.phase === 'breach' || v.run?.phase === 'access')
          this.reached.add(target)
      }
      this.target = target
    }
    if (v.phase === 'action') {
      const roots = new Map<string, number>()
      for (const s of v.servers) for (const p of s.root) roots.set(p.uid, this.roots.get(p.uid) ?? v.turn)
      this.roots = roots
    }
    state[28] = +!!v.successfulRun
    state[29] = +!!v.centralRuns?.includes('hq')
    state[30] = +!!v.centralRuns?.includes('rd')
    state[31] = +!!v.centralRuns?.includes('archives')
    for (const row of board) {
      if (row[1] === 14) {
        const { id } = v.servers[row[2] - 1]
        row[16] = this.runs.get(id) ?? 0
        row[17] = +this.reached.has(id)
      } else if (row[1] === 16) {
        const { uid } = v.servers[row[2] - 1].root[row[3] - 1]
        row[17] = v.turn - (this.roots.get(uid) ?? v.turn)
      }
    }
  }
}

// The synthetic access remains in the board even when we can link a basic
// choice to its physical source. A matching print alone never names a copy.
function accessLinks(v: View, { board, actions }: ReturnType<typeof compact>) {
  if (v.side !== 'runner' || v.phase !== 'access' || !v.accessing?.id) return
  const uid = v.focus?.uid
  if (!uid) return
  // Hand and discard faces have zero position. Walk only their top-level
  // rows, skipping any hosted children and all registration entries.
  let hand = 0, discard = 0
  const source = board.findIndex(b => {
    const face = b[1] === 5 ? v.corp.hand[hand++] : b[1] === 7 ? v.corp.discard[discard++]
      : b[1] === 16 ? v.servers[b[2] - 1].root[b[3] - 1] : undefined
    return face?.uid === uid
  })
  if (source < 0 || !board[source][0]) return
  actions.forEach((row, i) => {
    const a = v.actions[i]
    if (a.accessUid !== undefined || a.accessSource !== undefined ||
        (a.access !== 'steal' && a.access !== 'trash' && a.access !== 'leave')) return
    const access = board[row[2] - 1]
    if (access?.[1] !== 18 || access[0] !== board[source][0]) return
    row[2] = source + 1
    const target = board[(row[3] || row[2]) - 1]
    row[24] = target[2]
    row[25] = target[3]
  })
}

export function observation(v: View, opponent: Readonly<Record<string, number>>, previous?: readonly number[],
  liveIce = false, subroutines = false, useCaptions = false, history?: RunHistory, useCorpText = false,
  useAccessLinks = false, useRunnerDestinations = false): ReturnType<typeof compact> & { historyActions?: number[][] } {
  if (useRunnerDestinations && !useAccessLinks) throw Error('Runner destinations require compact 8')
  const destinations: number[] | undefined = useRunnerDestinations && v.side === 'runner' ? [] : undefined
  const row = compact(v, opponent, previous, destinations)
  return complete(v, row, liveIce, subroutines, useCaptions, history, useCorpText, useAccessLinks, destinations)
}

function complete(v: View, row: ReturnType<typeof compact>, liveIce: boolean, subroutines: boolean,
  useCaptions: boolean, history: RunHistory | undefined, useCorpText: boolean, useAccessLinks: boolean,
  destinations?: number[]) {
  if (subroutines && !liveIce) throw Error('Subroutine observations require live ice')
  if (useCaptions && !subroutines) throw Error('Caption observations require subroutine rows')
  if (history && !useCaptions) throw Error('Run history requires captions')
  if (useCorpText && !history) throw Error('Corp text requires run history')
  if (useAccessLinks && (!history || useCorpText)) throw Error('Access links require run history without Corp text')
  if (liveIce) enrich(v, row, subroutines)
  if (useCaptions) captions(v, row)
  history?.observe(v, row)
  if (useCorpText) corpText(v, row)
  if (useAccessLinks) accessLinks(v, row)
  // Development ablation of the current menu only. Keep ordinary compact 8
  // coordinates for the next zone-22 history row, even for the chosen run.
  if (destinations?.length) {
    const actions = row.actions.slice()
    destinations.forEach((address, i) => {
      if (actions[i][3]) return
      const target = row.board[address - 1]
      actions[i] = actions[i].slice()
      actions[i][3] = address
      actions[i][24] = target[2]
      actions[i][25] = target[3]
    })
    return { ...row, actions, historyActions: row.actions }
  }
  return row
}

type List = Readonly<Record<string, number>>
type Address = { slot: number; path: string; zone: number; duplicate: boolean }
type Link = { role: string; face?: Address }

// Only current projection paths are diagnostic output. Raw handles are local
// lookup keys. Registrations and facts never identify a physical copy.
function paths(v: View, board: number[][]) {
  const cards = new Map<string, Address>(), servers = new Map<string, Address>()
  const copies = new Map<number, number>()
  let cursor = board.findIndex(b => b[1] === 3)
  function address(path: string, zone: number): Address {
    if (board[cursor]?.[1] !== zone) throw Error('Unexpected projected path ' + path)
    return { slot: ++cursor, path, zone, duplicate: false }
  }
  function visit(f: Face, path: string, zone: number) {
    const ref = address(path, zone)
    // Opposing hand placeholders do not identify a selectable copy.
    if ((zone === 5 || zone === 6) && !f.id) return
    if (cards.has(f.uid)) throw Error('Duplicate projected handle at ' + path)
    cards.set(f.uid, ref)
    const id = board[ref.slot - 1][0]
    if (id) copies.set(id, (copies.get(id) ?? 0) + 1)
    f.hosted?.forEach((child, i) => visit(child, path + '.hosted.' + i, 17))
  }
  for (const side of ['corp', 'runner'] as const) {
    const i = Number(side === 'runner')
    visit(v[side].identity, side + '.identity', 3 + i)
    for (const [j, zone] of (['hand', 'discard', 'scored', 'other'] as const).entries())
      v[side][zone].forEach((f, k) => visit(f, side + '.' + zone + '.' + k, 5 + 2 * j + i))
  }
  v.rig.forEach((f, i) => visit(f, 'rig.' + i, 13))
  for (const s of v.servers) {
    servers.set(s.id, address(s.id, 14))
    s.ice.forEach((f, i) => visit(f, s.id + '.ice.' + i, 15))
    s.root.forEach((f, i) => visit(f, s.id + '.root.' + i, 16))
  }
  const prefix = cursor
  if (v.focus && !cards.has(v.focus.uid)) visit(v.focus, 'focus', 18)
  if (cursor > prefix + 1 || board.slice(cursor).some(b => b[1] <= 18))
    throw Error('Unsupported nested focus layout')
  for (const ref of cards.values()) ref.duplicate = (copies.get(board[ref.slot - 1][0]) ?? 0) > 1
  const card = (uid?: string) => uid ? cards.get(uid) : undefined
  const focus = card(v.focus?.uid)
  function resolve(a: Action) {
    const source: Link = card(a.card) ? { role: 'card', face: card(a.card) }
      : card(a.accessUid) ? { role: 'accessTool', face: card(a.accessUid) }
      : focus ? { role: 'focus', face: focus } : { role: 'none' }
    const mode = typeof a.mode === 'string' && servers.has(a.mode) ? a.mode : undefined
    const destination = a.server ?? a.fixedServer ?? a.serverInstall?.server ?? mode
    const server = destination && servers.get(destination)
    const ice = card(v.run?.ice)
    const only = a.runTargets?.length === 1 ? servers.get(a.runTargets[0]) : undefined
    const target: Link = card(a.target) ? { role: 'target', face: card(a.target) }
      : card(a.triggerSubject) ? { role: 'subject', face: card(a.triggerSubject) }
      : server ? { role: 'server', face: server }
      : card(a.breakQuote?.ice) ? { role: 'quotedIce', face: card(a.breakQuote?.ice) }
      : ice && a.subIndex !== undefined ? { role: 'subIndex', face: ice }
      : ice && (a.dynamic === 'pump' || a.dynamic === 'auto-pump-and-break' || a.breakCount)
        ? { role: 'dynamicIce', face: ice }
      : only ? { role: 'soleRun', face: only } : { role: 'none' }
    return { source, target }
  }
  return { prefix, focus, resolve }
}

/** E153 links only. Do not add captions, memory, choice labels, prices or
 * extra facts from the reference. RunHistory is the original compact 8 one.
 * Both projections receive the same already observed previous action here.
 */
export function inspectLinks(v: View, opponent: List, previous?: readonly number[], history = new RunHistory(),
  linkedChoices = false) {
  const base = observation(v, opponent, previous, true, true, true, history, false, true)
  const full = encode(v, opponent, {}, previous)
  return projectedLinks(v, base, full, linkedChoices)
}

// Compact 11 assigns a position only when the final public action rows
// still tie. A provisional tie can disappear when access tools or targets
// become known. Erase that position from the remembered choice as well.
function rankChoices(v: View, rows: number[][], remembered: number[][]) {
  for (let i = 0; i < rows.length; i++) {
    // Indexed subroutines use column 21 for the end-the-run effect.
    if (v.actions[i].kind !== 'choice' || v.actions[i].subIndex !== undefined) continue
    const row = rows[i]
    row[21] = 0
    for (let j = i - 1; j >= 0; j--) {
      const prior = rows[j]
      if (v.actions[j].kind !== 'choice' || v.actions[j].subIndex !== undefined ||
          !row.every((n, k) => k === 21 || prior[k] === n)) continue
      if (!prior[21]) remembered[j][21] = prior[21] = 1
      row[21] = prior[21] + 1
      break
    }
    remembered[i][21] = row[21]
  }
}

function projectedLinks(v: View, base: ReturnType<typeof compact>, full: ReturnType<typeof encode>, linkedChoices = false) {
  const { prefix, focus, resolve } = paths(v, full.board)
  const board = base.board.slice(0, prefix).map((b, i) => {
    const face = full.board[i]
    if (![0, 1, 2, 3, 20, 21].every(k => b[k] === face[k])) throw Error('Unaligned face layout')
    if (b[1] < 3 || b[1] === 14) return b
    if (face[15] !== Number(focus?.slot === i + 1)) throw Error('Unexpected focus marker')
    const copy = b.slice()
    copy[15] = face[15]
    return copy
  })
  // Replace synthetic access and all its addresses together. A detached
  // focus is its own projected face, even when another copy is visible.
  if (focus?.zone === 18) board.push(full.board[prefix].slice())
  const tail = base.board.slice(prefix + Number(base.board[prefix]?.[1] === 18))
  if (tail.some(b => b[1] <= 18) || base.board.some(b => b[20] > prefix || b[21] > prefix))
    throw Error('Compact fact would be retargeted')
  const links = v.actions.map(resolve)
  const actions = base.actions.map((a, i) => {
    const { source, target } = links[i], ref = full.actions[i]
    const row = a.slice()
    row[2] = source.face?.slot ?? 0
    row[3] = target.face?.slot ?? 0
    row[0] = ids.get(v.actions[i].id ?? v.actions[i].accessSource ?? '') ?? board[row[2] - 1]?.[0] ?? 0
    const pointed = board[(row[3] || row[2]) - 1]
    row[24] = pointed?.[2] ?? 0
    row[25] = pointed?.[3] ?? 0
    if (![0, 1, 2, 3, 24, 25].every(k => row[k] === ref[k])) throw Error('Unaligned projected action ' + i)
    return row
  })
  if (linkedChoices) rankChoices(v, actions, base.actions)
  return { base, focus, links, row: { state: base.state, board: board.concat(tail), actions } }
}

function checkHistory(profile: PolicyProfile, history?: RunHistory) {
  if (profile.linked_choices !== undefined && !validProfile(profile)) throw Error('Invalid linked choice profile')
  if (!!profile.structured_runs !== !!history?.structured || (profile.structured_runs && !profile.current_links))
    throw Error('Mismatched structured run history')
}

/** Policy, referee and expanded replay share the same current-menu rule.
 * Keep the compact 8 selection in zone 22 even if compact 9 relinks it. */
export function policyObservation(v: View, opponent: List, previous: readonly number[] | undefined,
  profile: PolicyProfile, history?: RunHistory): ReturnType<typeof observation> {
  checkHistory(profile, history)
  if (profile.current_links) {
    if (!history || !validProfile(profile)) throw Error('Current links require compact 8')
    const { row, base } = inspectLinks(v, opponent, previous, history, profile.linked_choices)
    return { ...row, historyActions: base.actions }
  }
  return observation(v, opponent, previous, profile.live_ice, profile.subroutines, profile.captions, history,
    profile.corp_text, profile.access_links)
}

/** With no prompt focus, compact 8 and the full reference start from exactly
 * the same acting-seat projection. Reduce a private copy and retain the
 * original v2 rows for all layout, marker and action address checks. Never
 * share across decisions. A present focus can affect action resolution even
 * when its face is already on the board, so keep the independent projections. */
export function auditObservation(v: View, opponent: List, previous: readonly number[] | undefined,
  profile: PolicyProfile, history?: RunHistory): ReturnType<typeof observation> {
  if (!profile.current_links || v.focus !== undefined)
    return policyObservation(v, opponent, previous, profile, history)
  checkHistory(profile, history)
  if (!history || !validProfile(profile)) throw Error('Current links require compact 8')
  const full = encode(v, opponent, {}, previous)
  const compact = reduce(v, { state: full.state, board: full.board.map(b => b.slice()),
    actions: full.actions.map(a => a.slice()) }, previous)
  const base = complete(v, compact, true, true, true, history, false, true)
  const { row } = projectedLinks(v, base, full, profile.linked_choices)
  return { ...row, historyActions: base.actions }
}

/** One per seat and transcript. Only the immutable, handle-free registrations
 * can be packed once. Derive them from the first complete acting projection,
 * never from the native actor or a previous deal. Reproject every live row. */
export function auditPacker(opponent: List, profile: PolicyProfile, history?: RunHistory) {
  const fixed = Object.freeze({ ...opponent }), empty = Object.freeze({})
  let cached: { side: View['side']; list: List; prefix: Int16Array } | undefined
  return (v: View, previous: readonly number[] | undefined, choice: number) => {
    const prefix = cached?.side === v.side && cached.list === v.decklist ? cached.prefix : undefined
    const input = prefix ? policyView(v, empty, v.focus, profile.structured_runs ? v.eventCount : undefined) : v
    const row = auditObservation(input, prefix ? empty : fixed, previous, profile, history)
    const packed = pack(row, prefix)
    if (!prefix && v.decklist && Object.isFrozen(v.decklist)) {
      const size = Object.keys(v.decklist).length + Object.keys(fixed).length
      if (row.board.findIndex(b => b[1] === 3) !== size) throw Error('Unexpected registration layout')
      const start = 4 + dimensions.state
      cached = { side: v.side, list: v.decklist, prefix: packed.slice(start, start + size * dimensions.board) }
    }
    // History keeps compact-8 addresses even with linked choices.
    // Restore them independently from the current action addresses.
    const selected = (row.historyActions ?? row.actions)[choice]
    if (prefix) {
      if (selected[2]) selected[2] += prefix.length / dimensions.board
      if (selected[3]) selected[3] += prefix.length / dimensions.board
    }
    return { packed, selected }
  }
}

export function words(row: ReturnType<typeof compact>) {
  return pack(row)
}

function pack({ state, board, actions }: ReturnType<typeof compact>, prefix?: Int16Array) {
  const offset = (prefix?.length ?? 0) / dimensions.board
  const b = board.length + offset, a = actions.length
  if (!b || !a || b > 0x7fff || a > 0x7fff) throw Error('Invalid policy row counts')
  const data = new Int16Array(4 + dimensions.state + b * (dimensions.board + 1) + a * dimensions.actions)
  data[0] = b
  data[1] = a
  data[2] = -1 // Unchosen action. The outcome in word 3 starts at zero.
  // Pack without allocating flattened copies. Check each row separately so
  // short and long rows cannot cancel out and shift the feature boundaries.
  let next = 4
  function write(row: number[], width: number) {
    if (row.length !== width) throw Error('Invalid policy row width')
    for (let i = 0; i < width; i++) {
      const n = row[i]
      if (!Number.isFinite(n)) throw Error('Missing or invalid policy feature')
      data[next++] = n
    }
  }
  write(state, dimensions.state)
  if (prefix) {
    data.set(prefix, next)
    next += prefix.length
  }
  // Only host/server and source/target columns hold absolute addresses.
  // Zero means absent. Server number, position and history stay unchanged.
  for (const row of board) {
    const start = next
    write(row, dimensions.board)
    if (offset) {
      if (row[20]) data[start + 20] += offset
      if (row[21]) data[start + 21] += offset
    }
  }
  for (const row of actions) {
    const start = next
    write(row, dimensions.actions)
    if (offset) {
      if (row[2]) data[start + 2] += offset
      if (row[3]) data[start + 3] += offset
    }
  }
  data.fill(-1, next) // One unknown label per board row.
  return data
}
