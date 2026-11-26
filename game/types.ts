export type Side = 'corp' | 'runner'
export type MissionId =
  | 'receipt'
  | 'terms'
  | 'license'
  | 'line'
  | 'vault'
  | 'clinic'
  | 'photo'
  | 'fraud'
  | 'envelopes'
  | 'ballots'
  | 'renew'
  | 'seal'
export type MissionView = { id: MissionId; progress: number[]; targets: string[] }
type SeatSetup = { hand?: string[]; discard?: string[]; credits?: number }
export type MissionSetup = {
  corp?: SeatSetup
  runner?: SeatSetup
  servers?: { id: string; ice?: string[]; root?: string[] }[]
}
export type Face = {
  uid: string
  id?: string
  rezzed?: boolean
  // Disclosed Corp card still lying facedown on the table or in Archives.
  facedown?: boolean
  counters?: Record<string, number>
  hosted?: Face[]
  strength?: number
  iceTypes?: string[]
  advancement?: number
  subs?: { label: string; broken: boolean; fired: boolean }[]
  selected?: boolean
  face?: number
  title?: string
}
export type Player = {
  identity: Face
  hand: Face[]
  discard: Face[]
  scored: Face[]
  deck: number
  deckOrder?: string[]
  credits: number
  points: number
  goal: number
  clicks: number
  handSize: number
  memory?: number
  maxMemory?: number
  tags?: number
  badPub?: number
  playedDouble?: boolean
  other: Face[]
}
export type Server = { marked?: boolean; id: string; label: string; ice: Face[]; root: Face[] }
// Indices always refer to the complete list on this ice, including broken rows.
export type BreakPlan = { ice: string; subs: number[] }
// Only one plan may accompany a move. IDs refer to physical cards.
export type MovePlan = { trashInstalled?: string[]; breakPlan?: BreakPlan; discards?: string[] }

export type BreakQuote = {
  ice: string
  eligible: number[]
  native?: number[]
  nativeLimit?: number
  max: number
  boost: number
  price: number
  per: number
  clicks?: number
  // A specialty ability authorizes just one activation. Its cost can
  // include counters, trashing a card, or credits per selected row.
  otherCost?: string
  exact?: number
}
export type Action = {
  key: string
  kind: string
  label: string
  card?: string
  server?: string
  target?: string
  dynamic?: string
  secondary?: boolean
  breakQuote?: BreakQuote
  subIndex?: number
  // Remaining selections, on a discard choice or a safe end-turn shortcut.
  discardCount?: number
  replaces?: string[]
  installCost?: number
  // An effect can fix the destination while the player chooses a card.
  fixedServer?: string
  // Trashing during a Corp install. Minimum is for ice affordability.
  // Required identifies conflicting root cards. Cost assumes keeping every
  // optional card, and is omitted when splitting an install/rez discount.
  serverInstall?: {
    server: string
    zone: 'ice' | 'root'
    minimum: number
    required?: string[]
    cost?: number
    inwardFrom?: string
  }
  clickCost?: number
  cardPick?: boolean
  abilityIndex?: number
  id?: string
}
export type ResourceChange = {
  side: Side
  kind: 'credits' | 'runCredits' | 'storedCredits' | 'tags'
  amount: number
  source: string
  bank?: string
}
export type View = {
  // Signed changes from this decision, with seat-visible causes only.
  resources?: ResourceChange[]
  side: Side
  mission?: MissionView
  // Initial composition for the viewing seat. Never shuffled order or the other deck.
  decklist?: Record<string, number>
  turn: number
  active: Side
  decision: Side
  phase: string
  corp: Player
  runner: Player
  rig: Face[]
  servers: Server[]
  actions: Action[]
  log: string[]
  // Total events visible to this viewer on this branch. Absent on older recordings.
  logCount?: number
  prompt?: string
  pickProgress?: { picked: string[]; limit: number }
  focus?: Face
  run?: { server: string; phase: string; position: number; credits?: number; ice?: string }
  holding?: boolean
  manualFunding?: boolean
  manualWindows?: boolean
  stops?: import('./engine/timing.ts').Policies
  window?: import('./engine/timing.ts').Stop
  agendaWin?: { source: string; from?: string; previous: number }
  failedDraw?: number
  winner?: Side
  reason?: string
  flatline?:
    | { kind: 'damage'; source?: string; amount: number; type: 'net' | 'meat' | 'core'; grip: number; tags: number }
    | { kind: 'handSize'; limit: number }
}
export type Frame = { corp: View; runner: View; omni?: View; reversible: boolean }
