// Frozen inline effects interrupted after the chosen input was committed.
import { synchronous } from '../synchronous.mjs'

const pending = (...Pending) => ({ committed: { Pending } })
const active = event => ({ event, completed: 0 })
const play = { play: true, completed: 0 }
const use = ability => ({ ability, completed: 0 })
const batches = {
  delayed: [
    [515, {step:'SuccessfulRunCopy'}],
    [547, {step:'StrengthAfterDerez'}],
    [556, {step:'PaidHost'}],
    [1630,{step:'InstalledUntilTurnEnd'}],
    [1649,{step:'InstalledUntilRunEnd'}],
    [1807,{step:'ProtectTitle'}],
  ],

  obligations: [
    [486, {step:'AfterExpend'}],
    [546, pending('RemoveFromRig')],
    [565, {step:'ReportPreventedHit'}],
    [567, {step:'NameAgenda'}],
    [1097,{step:'ProgramSwap',select:'q'}],
    [1104,{...pending('OfferBottomStack'),accept:true}],
    [1602,{step:'DetachedOffer',select:'t'}],
    [1689,{step:'ReturnForSteal'}],
    [1817,{step:'Purchase'}],
  ],
  guards: [
    [523, {step:'PowerRemains'}],
    [579, {step:'FinishLease'}],
    [1034, {step:'RunDenied'}],
    [1680,{step:'DerezRemainder'}],
    [1699,{step:'DerezRemainder'}],
    [1805,{step:'NoModesLeft'}],
  ],

  continuations: [
    [522, {step:'ShuffleHeld'}],
    [545, {step:'MoveToHq'}],
    [577, {step:'FinishGroup',settleGroup:true}],
    [1095, {run:true, interface:true}],
    [1577,{step:'RemoveAccess'}],
    [1597,{step:'HostAccess', accept:true}],
    [1601,{step:'PaidSwap',run:true}],
    [1661,{...pending({Runner:'MoveHost'}),select:'ice'}],
  ],
  reactions: [
    [518,{step:'TrashAtRunEnd'}],
    [534, {ability:0,completed:1,forcedDecline:true}],
    [552,{step:'PreventScore'}],
    [553, {step:'CommittedProtection'}],
    [1054, {...use(0),emptyBreach:true}],
    [1594,use(1)],
    [1595,{play:true,completed:1}],
    [1614,{step:'TrashAtRunEnd'}],
    [1637,{step:'RedrawIfAble'}],
    [1660,{ability:0,completed:2}],
    [1808, pending({SetFace:1})],
  ],

  resumes: [
    [488, {step:'ResumeDeal', passStart:true}],
    [1032, {step:'RezOrReturn'}],
    [1053, {step:'AccessReplacement'}],
    [1086, {step:'FollowCopy'}],
  ],

  picks: [
    [484, pending({ Corp: 'TrashFromHand' })],
    [504, {step:'FireAfterRez'}],
    [562, {step:'TrashUpTo'}],
    [722, {step:'ProtectRig'}],
    [729, { committed:'Expose' }],
    [746, pending({OfferJackOut:{named:false}})],
    [754, {step:'ProtectBreak'}],
    [763, {step:'OrderInspected'}],
    [1033, pending({Runner:'Reward'})],
    [1045, pending({Runner:{InstallOtherProgramFree:'Caissa'}})],
    [1058, { committed:'PaidBreak', run:true }],
    [1065, { committed:'PaidInterface', run:true }],
    [1583, pending({RunnerPile:{CounterForfeit:2}})],
    [1627, { committed: 'InstallBenefit' }],
    [1678, pending({OfferJackOut:{named:false}})],
    [1685, {step:'Redirect'}],
    [1820, pending({Corp:{Orders:'ShuffleOneFromHq'}})],
  ],
  material: [
    [501, {step:'DerezForPower'}],
    [539, {step:'AfterAgendaInstall', select:'q', install:'new'}],
    [573, active('Activated')],
    [575, {step:'RecallAgendas'}],
    [764, {step:'BoostForTurn'}],
    [1037, {...pending({BadPublicity:1}),offRun:true}],
    [1056, {step:'InstallWithDiscount'}],
    [1083, { committed:'InstallBenefit' }],
    [1111, pending({Damage:['Net',1]})],
    [1582, {step:'DerezAndLock'}],
    [1592, pending('TrashSourceAsCost',{TrashRandomHq:{by:'corp',count:2}})],
    [1612, {step:'RandomBottom'}],
    [1634, pending({Corp:{Orders:'Intercept'}})],
    [1643, { committed:'InstallBenefit' }],
    [1825, {step:'ReverseToScore'}],
    [1826, {step:'CounterSurvey'}],
  ],

  decisions: [
    [533, {step:'EnterOnAccess',run:true}],
    [742, {step:'EnterHosted', run:true}],
    [1088, {step:'BottomBreaker'}],
    [1093, { counter: 'advancement', completed: 0 }],
    [1581, {step:'RunNow'}],
    [1587, {step:'Reorder'}],
    [1600, { counter: 'power', completed: 0 }],
    [1619, use(0)],
    [1632, pending({ Corp: { AlternateTrash: { side: 'corp', reward: 5, draw: 1 } } })],
    [1636, pending({ Corp: { Batch: { ShuffleRig: 1 } } })],
    [1806, {step:'ReverseInstall'}],
    [1828, {step:'ReverseInstall'}],
    [1837, {step:'PointConversion'}],
  ],
}

export function settlements({ material, hash, menu, fixtures, cases }) {
  return Object.entries(batches).map(([name, entries]) => [
    'settle-' + name,
    entries.map(([i, resume]) => synchronous(fixtures[i], i, cases[i].expected, material, hash, resume, menu))
  ])
}
