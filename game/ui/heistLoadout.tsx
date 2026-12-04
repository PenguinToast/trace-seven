import { useCardArt } from './cards/artwork.ts'
import { RunnerRoster, runnerName } from './heistRunners.tsx'
import { useState } from 'react'
import { cards } from '../catalog.ts'
import { responseFor } from '../heist/response.ts'
import { network } from '../heist/contacts.ts'
import { availablePresets, breakerSlot, guestCards, guestLimit, kitFor, nextUnlock, openerFor, pinOnly, loanPreset, personalFor, pinSpare, poolFor, presets, rigFor, runnerFor, sideboardFor, sideboardLimit, spareBreakers, startWith, validSideboard, type ChoiceGain } from '../heist/kits.ts'
import { guestGoals } from '../heist/roster.ts'
import { jobNames, leadFor, leadsFor, raid, runnerIds, type Collection, type Heist, type RunnerKey } from '../heist/model.ts'
import { pinnedOpening, prepKit } from '../heist/rules.ts'
import { archiveGuard, corps, factionKeys, planFor } from '../heist/plans.ts'
import { breakerTips, HeistCard, title } from './heistCards.tsx'
import { factions } from './deckPicker.tsx'
import { levels } from './heistSymbols.ts'
import { missionName } from './heistContracts.tsx'
import { Glyph } from './icons.tsx'
import { Details, Modal, identityName } from './shared.tsx'
import './heistLoadout.css'

function Art({ id }: { id: string }) {
  const cardArt = useCardArt()
  return <span className="loadoutArt" style={{ backgroundImage: 'url(' + cardArt(cards[id].art) + ')' }} />
}

export function RunnerPicker({ h, runner, collection }: {
  h: Heist; runner: (id: RunnerKey) => void; collection: Collection
}) {
  const [open, show] = useState(false)
  const current = runnerFor(h)
  const fixed = !collection.attempts
  return <>
    <button className="heistSide" aria-label={fixed ? 'Your Runner · Zahya' : 'Choose Runner'} aria-description={current.summary}
      aria-haspopup="dialog" onClick={() => show(true)}>
      <Art id={current.identity} />
      <span><small>{factions[cards[current.identity].faction]} · Runner</small><strong>{current.title}</strong></span>
      <Glyph name={fixed ? 'info' : 'swap'} />
    </button>
    {open && <RunnerRoster c={collection} current={h.runner ?? 'criminal'} close={() => show(false)}
      choose={fixed ? undefined : runner} />}
  </>
}

export function MatchupRecords({ records }: { records: Collection['records'] }) {
  if (!records || !Object.keys(records).length) return null
  return <section>
    <h3>Matchups cleared · {Object.keys(records).length}/{factionKeys.length * runnerIds.length}</h3>
    <table className="heistRecords" aria-label="Highest security cleared by matchup">
      <thead><tr><th>Runner</th>{factionKeys.map(c =>
        <th key={c} scope="col">{c === 'hb' ? 'HB' : corps[c].name}</th>
      )}</tr></thead>
      <tbody>{runnerIds.map(r => <tr key={r}>
        <th scope="row">{runnerName(r)}</th>
        {factionKeys.map(c => {
          const level = records[r + '/' + c]
          return <td key={c} data-level={level}>{level ? levels[level - 1] : '–'}</td>
        })}
      </tr>)}</tbody>
    </table>
  </section>
}

const hints: Record<string, string> = {
  penumbral_toolkit: '4₡ for runs · Free after a successful HQ run',
  cezve: '2 recurring credits for central runs',
  concerto: 'Take your top card. Its cost funds a run.',
  tranquilizer: 'Derez host ice at 3 virus counters',
  poison_vial: 'Break up to 2 more subroutines',
  no_free_lunch: 'Take 3₡ or remove a tag',
  blueberry_diesel: 'Filter the top 2 cards and draw 2',
  lucky_charm: 'After HQ, prevent an end-the-run effect',
  maglectric_rapid_748_mod: 'Derez a Corp card on a successful HQ run',
  capybara: 'Derez ice you bypass',
  backstitching: 'Bypass ice on your mark',
  red_team: '3₡ on success at a central not yet run this turn',
  baklan_bochkin: 'Spend counters and take a tag to derez ice',
  fermenter: 'Cash out 2₡ per virus counter',
  running_hot: 'Take 1 core damage to gain 3 clicks',
  wildcat_strike: 'Corp chooses · Gain 6₡ or draw 4',
  katorga_breakout: 'Recover a card on a successful run',
  monkeywrench: 'Weaken all ice on one server',
  leech: 'Spend counters from central runs for −1 ice strength',
  the_wizards_chest: 'Free install after successful runs on all 3 centrals',
  nurse_hanh: 'Draw 2 when Archives reveals 2+ cards',
  moshing: 'Trash 3 to gain 3₡ and draw 3',
  mystic_maemi: 'Companion · Credits for events',
  trickster_taka: 'Companion · Fund programs during runs',
  gachapon: 'Search the top 6 and save 2₡ on an install',
  audrey_v2: 'Trash on access to fuel this breaker',
  demolisher: 'Cheaper trashing and a 1₡ refund',
  cookbook: 'Extra counter on new viruses',
  fencer_fueno: 'Companion · Credits after a successful run',
  keiko: 'Earn 1₡ from companions each turn',
  strike_fund: 'Gain 4₡, or 2₡ if trashed',
  paladin_poemu: 'Companion · Credits for most installs',
  stoneship_chart_room: 'Draw 2 or charge an installed card',
  devadatta_drone: 'Spend a counter for R&D +1 access',
  pelangi: 'Give ice an extra subtype',
  hippocampic_mechanocytes: 'Take 1 meat damage for more hand space',
  stowaway: '2₡ per successful run on this server',
  simulchip: 'Reinstall a trashed program for 3₡ less',
  pantograph: 'Agendas pay 1₡ and let you install a card',
  the_artist: 'Earn credits or discount an install',
  slap_vandal: 'Break 1 subroutine on the host ice',
  living_mural: 'Break sentries on this server',
  self_modifying_code: 'Find and install a program from your deck',
  environmental_testing: '4 program or hardware installs pay 9₡',
  telework_contract: 'Take 3₡ once per turn, 3 times',
  tailgate: 'Run HQ for 2 extra accesses. Costs 1₡ less per ice.',
  tread_lightly: 'Run any server. Ice costs 3₡ more to rez during the run.',
  alarm_clock: 'Run HQ at turn start',
  joy_ride: 'Run R&D to draw 5',
  bravado: 'Run a protected server for 6₡ plus 1₡ per ice passed.',
  trick_shot: 'Run R&D, then you may run a remote',
  into_the_depths: 'Pass ice for rewards',
  spree: 'Move trojans on a run',
  devil_charm: 'Weaken ice by 6',
  scrounge: 'Install a program from your heap for an extra click',
  airbladex_jsrf_ed: 'Prevent net damage on runs',
  raindrops_cut_stone: 'Draw for firing subroutines',
  rigging_up: 'Save 3 on an install',
  jailbreak: 'HQ or R&D success · Draw 1 and access 1 extra card',
  deep_dive: 'Hit all 3 centrals to search the top 8',
  s_dobrado: 'Bypass central ice',
  dreamnet: 'Draw 1 on your first successful run each turn',
  steelskin_scarring: 'Draw 3, or 2 if trashed',
  ashen_epilogue: 'Recycle your heap. Draw 5',
  azimat: '2 credits for trashing',
  gourmand: 'Trash a non-agenda on access for free and draw 1',
  overclock: '5 credits for a run',
  creative_commission: 'Gain 5₡. Lose 1 click if you have one left.',
  lie_low: 'Draw 4 or clear 2 tags',
  vrcation: 'Draw 4. Lose 1 click if you have one left.',
  pinhole_threading: 'Reach another server’s root',
  kompromat: 'Bad publicity or derez ice',
  transfer_of_wealth: 'Take a tag on HQ to drain the Corp',
  basilar_synthgland_2kvj: '2 core damage for +1 click per turn',
  illumination: 'Run R&D to install up to 3 cards',
  carpe_diem: 'Gain 4₡. You may run your mark.',
  finality: '1 core damage for 3 extra R&D accesses',
  ghosttongue: 'Core damage for cheaper events',
  marrow: 'Console · +3 hand size, 1 core damage on install',
  chastushka: 'Sabotage 4 instead of breaching HQ',
  coalescence: '2 credits per counter',
  flux_capacitor: 'Break host ice to recharge',
  dr_nuka_vrolyck: 'Draw 3 for a click and counter',
  daeg_first_net_cat: 'Recharge on agendas',
  always_have_a_backup_plan: 'Miss a run, then retry past the last ice',
  rejig: 'Return installed gear to discount its replacement',
  maintenance_access: 'Spend 2 clicks to reach HQ via Archives',
  spec_work: 'Trash an installed program for credits and cards',
  take_a_dive: '1 bad publicity on HQ or R&D success if a subroutine fired',
  solidarity_badge: 'Trash a Corp card to bank a draw or clear a tag',
  window_of_opportunity: 'Install and run. Derez one guard',
  pennyshaver: 'Cash out credits from successful runs',
  virtuoso: 'Run your mark to reach HQ',
  eye_for_an_eye: 'HQ +1 access, take a tag. Trash from grip on access',
}
const presetName: Record<string, string> = { signature: 'Kit', faction: 'Faction', protection: 'Protect', denial: 'Deny', pressure: 'Pressure' }
const copies = (list: string[], id: string) => list.filter(item => item === id).length

function breakerLabel(h: Heist, id: string) {
  const base = breakerSlot(h, id)!
  return ['Barriers', 'Code gates', 'Sentries'][runnerFor(h).breakers.indexOf(base)]
}

function Editor({ h, goal, additions, save, close }: { h: Heist; goal: string; additions: string[]; save: (list: string[]) => void; close: () => void }) {
  const [list, setList] = useState(() => sideboardFor(h))
  const [inspected, inspect] = useState<string>()
  const [incoming, swap] = useState<string>()
  const plan = planFor(h)
  const archives = archiveGuard(h)
  const watch = responseFor(h)
  const pool = poolFor(h)
  const recipes = availablePresets(h)
  const next = nextUnlock(h.kitCount ?? Infinity)
  const guests = guestCards(h)
  const owners = new Map(guests.map(g => [g.card, runnerName(g.id)]))
  const limit = guestLimit(h)
  const guestCount = list.filter(id => owners.has(id)).length
  const guestFull = (id: string) => owners.has(id) && guestCount >= limit
  const mustReplaceGuest = incoming && guestFull(incoming)
  const canReplace = (id: string) => id !== incoming && (!mustReplaceGuest || owners.has(id))
  const active = pool.filter(id => list.includes(id))
  const runner = runnerFor(h)
  const rig = h.job === 'hq' ? rigFor(h) : prepKit(h).rig
  // Ignore the current pin when checking what the route guarantees anyway.
  const guaranteed = h.job === 'hq' || (h.edition ?? 0) >= 14 ? [] : prepKit({ ...h, sideboard: presets(h).denial }).hand
  const spares = spareBreakers(h)
  const carried = list.find(id => spares.includes(id))
  const loan = loanPreset(h)
  const loanId = h.lender && network[h.lender].card
  const site = raid(h)
  const matches = (ids: string[]) => list[0] === ids[0] && list.length === ids.length &&
    active.every(id => copies(list, id) === copies(ids, id))
  const groups = [
    ...(spares.length ? [{ label: '1 spare breaker · Pay to install', ids: spares }] : []),
    ...[h.signature, ...h.loot].map(id => ({
      label: (id === h.signature ? 'Signature' : 'Loot') + ' · ' + cards[id].title,
      ids: kitFor(h, id).support,
      lootKit: id !== h.signature && h.sites ? id : undefined,
    })),
    { label: identityName(cards[runner.identity].title), ids: personalFor(h) },
    { label: 'Guest cards · ' + guestCount + '/' + limit + ((h.kitCount ?? 0) < guestGoals.all ? ' · Mastered teammates' : ' · Mastered Runners'),
      ids: guests.map(g => g.card) },
    ...(h.lender ? [{ label: 'Loan · ' + network[h.lender].name, ids: [network[h.lender].card] }] : []),
    ...(h.suppliers?.length ? [{ label: 'City contacts · Any route · 1 copy each', ids: h.suppliers.map(id => network[id].stock) }] : []),
    { label: 'Tactics', ids: pool },
  ]
  function update(next: string[]) {
    swap(undefined)
    setList(next)
  }
  // Replace the last copy so the first slot (opening pick) survives when possible.
  function remove(id: string) {
    const next = [...list]
    next.splice(list.lastIndexOf(id), 1, ...(incoming ? [incoming] : []))
    update(next)
  }
  return <Modal label="Edit sideboard" close={close} wide>
    <div className="boardEditor">
      <h2>Sideboard <span aria-live="polite">{list.length}/6</span></h2>
      <div className="boardPool">
        <div className="boardBrief">
          <strong>{site ? missionName(site) : jobNames[h.job]}</strong> · {goal}
          {pinnedOpening(h) && <div>Start with {title(leadFor(h))}, one support card and three random cards.</div>}
          {(plan || h.dossier?.ice) && <div>Finale · {[plan && plan.title + ' · ' + plan.focus, h.dossier?.ice && 'Main ice · ' + h.dossier.ice + ' (11 of 15)'].filter(Boolean).join(' · ')}</div>}
          {archives && <div>{watch?.triggered && watch.target === 'hq' ? 'HQ gets the Server 1 guard' : 'HQ starts open'} · Archives {archives.ice ? '· ' + cards[archives.ice].title : 'guarded'}</div>}
          {!!rig.length && <div>Installed · {rig.map(id => cards[id].title).join(' · ')}</div>}
        </div>
        <div className="boardIntro">Use + to add or swap.{h.job !== 'hq' && ' Your six cards carry over between jobs.'}</div>
        {next && <p className="boardNext">At {next.count} signatures · {next.reward}</p>}
        {!!h.guests?.length && !guests.length && <p className="boardNext">Guest cards come from mastered Runners. Cards already in your kit appear only once.</p>}
        {recipes.length > 1 && <><small>Fill all six slots</small><div className="boardPresets" role="group" aria-label="Presets">
          {recipes.map(([key, ids]) => <button key={key}
            aria-pressed={matches(ids)}
            onClick={() => update(ids)}>{key === 'faction' && (h.edition ?? 0) >= 6 ? runner.title : presetName[key]}</button>)}
        </div></>}
        {loan && h.lender && loanId && <div className="boardLoan">
          <div>
            <strong>{network[h.lender].name} · {cards[loanId].title}</strong>
            <button disabled={copies(list, loanId) >= sideboardLimit(loanId, h)}
              aria-pressed={incoming === loanId}
              onClick={() => list.length < 6 ? update([...list, loanId]) : swap(incoming === loanId ? undefined : loanId)}>
              {list.length < 6 ? 'Add one' : 'Swap one'}
            </button>
          </div>
          <div>
            <span>Preset · Start with {cards[loan.cards[0]].title}</span>
            <button aria-pressed={matches(loan.cards)} onClick={() => update(loan.cards)}>
              {matches(loan.cards) ? 'Loaded' : 'Replace all six'}
            </button>
          </div>
          <span>{loan.plan}</span>
          {cards[network[h.lender].card].subtypes.includes('console') &&
            (h.signature === 'swift' || h.loot.includes('swift')) && <span>Uses Swift’s console slot.</span>}
        </div>}
        {groups.filter(group => group.ids.some(id => groups.find(g => g.ids.includes(id)) === group)).map(group => <section key={group.label}>
          <div className="boardKit">
            <small>{group.label}</small>
            {'lootKit' in group && group.lootKit && <button
              aria-label={'Use ' + cards[group.lootKit].title + ' kit'}
              onClick={() => update(presets({ ...h, signature: group.lootKit! }).signature)}>
              Fill all six
            </button>}
          </div>
          <div className="boardGroup">{group.ids.filter(id => groups.find(g => g.ids.includes(id)) === group).map(id => {
            const count = copies(list, id), card = cards[id]
            const replaces = spares.includes(id) && carried && carried !== id ? carried : undefined
            return <div className="boardRow" key={id} data-used={!!count || undefined}
              role="group" aria-label={card.title + ' · ' + count + ' of ' + sideboardLimit(id, h)}>
              <button aria-label={'Inspect ' + card.title} data-preview={card.art} aria-haspopup="dialog" onClick={() => inspect(id)}>
                <Art id={id} />
                <span><strong>{card.title}{additions.includes(id) && <em className="boardAdded"> · New</em>}</strong>
                  {owners.has(id) && owners.get(id) + ' · '}{card.subtypes.includes('console') && (h.signature === 'swift' || h.loot.includes('swift')) ? 'Uses Swift’s console slot'
                    : card.subtypes.includes('console') && list.some(k => k !== id && cards[k].subtypes.includes('console'))
                      ? 'Only one console at a time'
                      : spares.includes(id) ? (rig.includes(id) ? 'Already installed' : guaranteed.includes(id) ? 'Already in hand' :
                        [breakerLabel(h, id) + ' · ' + card.cost + '₡', replaces ? 'Replaces ' + title(replaces) : breakerTips[id]].filter(Boolean).join(' · ')) : hints[id]}</span>
              </button>
              <button aria-label={(incoming ? 'Replace ' : 'Remove ') + card.title} disabled={!count || !canReplace(id)}
                onClick={() => remove(id)}><Glyph name="minus" /></button>
              <span aria-label={count + ' copies'}>{count}</span>
              <button aria-label={replaces ? 'Replace ' + title(replaces) + ' with ' + card.title : 'Add ' + card.title} disabled={count >= sideboardLimit(id, h) || (spares.includes(id) && (rig.includes(id) || guaranteed.includes(id)))} aria-pressed={incoming === id}
                onClick={() => replaces ? update(list.map(card => card === replaces ? id : card))
                  : list.length < 6 && !guestFull(id) ? update([...list, id]) : swap(incoming === id ? undefined : id)}>
                <Glyph name="plus" /></button>
            </div>
          })}</div>
        </section>)}
      </div>
      <div className="boardSave">
        <div>
          <strong aria-live="polite">{incoming ? (mustReplaceGuest ? 'Swap a guest for ' : 'Swap one for ') + cards[incoming].title : list.length ? 'Starting support' : 'Empty sideboard'}</strong>
          {incoming ? <button onClick={() => swap(undefined)}>Cancel</button> :
            <button className="primary" disabled={!validSideboard(list, h)} onClick={() => { save(list); close() }}>
              {list.length === 6 ? 'Apply' : 'Add ' + (6 - list.length) + ' more'}
            </button>}
        </div>
        <div className="boardTargets" role="group" aria-label={incoming ? 'Replace one copy' : 'Starting support'}>
          {active.map(id => <button key={id} disabled={!canReplace(id)}
            aria-label={(incoming ? 'Swap out ' : 'Start with ') + cards[id].title}
            aria-pressed={incoming ? undefined : id === list[0]}
            onClick={() => incoming ? remove(id) : update(startWith(list, id))}>
            {!incoming && id === list[0] && <Glyph name="check" />}{copies(list, id)}× {cards[id].title}
          </button>)}
        </div>
      </div>
      {inspected && <Modal wide label={cards[inspected].title} close={() => inspect(undefined)}>
        <Details card={cards[inspected]} />
      </Modal>}
    </div>
  </Modal>
}

type OpeningGroup = { label: string; ids: string[] }

// Choosing a lead only changes the guaranteed draw. A new support may
// replace a deck slot, so show the outgoing card before the player picks.
function OpeningPicker({ h, lead, selected, groups, choose, fresh, reset, edit, installed = [] }: {
  h: Heist; lead?: boolean; selected: string; groups: OpeningGroup[]; choose: (id: string) => void
  fresh: string[]; reset?: boolean; edit?: () => void; installed?: string[]
}) {
  const [open, show] = useState(false)
  const label = lead ? 'Lead card' : 'Support card'
  const source = lead ? 'Your signature stays ' + title(h.signature) + '.'
    : pinnedOpening(h) ? 'Both stay in hand on a redraw.' : ''
  const other = lead ? sideboardFor(h)[0] : leadFor(h)
  const added = fresh.length > 0
  const duplicate = installed.includes(selected)
  const heading = lead ? 'Choose your lead' : 'Choose your support'
  return <>
    <div className={'boardEntry' + (lead ? ' leadSlot' : !edit ? ' guidedPin' : '')} data-gains={added || undefined}>
      <button className="openingButton" aria-label={label} aria-description={title(selected) + ' · Starts in hand'}
        aria-haspopup="dialog" onClick={e => { e.currentTarget.focus({ preventScroll: true }); show(true) }}>
        <Art id={selected} />
        <span className="openingName">
          <small>{duplicate ? <b>Also installed</b> : <>{lead ? 'Lead' : 'Support'}
            {reset ? <b> · Reset</b> : added && !edit ? <b> +{fresh.length}</b> : !lead && leadsFor(h).length === 1 && ' · In hand'}</>}</small>
          <strong>{title(selected)}</strong>
        </span>
        <Glyph name="chevron" />
      </button>
      {edit && <div className="manageBoard">
        <button aria-haspopup="dialog" onClick={edit}
          aria-label={'Edit sideboard' + (added ? ' · ' + fresh.length + ' new choices' : '')}>
          <Glyph name="edit" /><span>Edit<span className="boardEditWord"> sideboard</span>{added && <b> +{fresh.length}</b>}</span>
        </button>
      </div>}
    </div>
    {open && <Modal wide label={heading} close={() => show(false)}>
      <section className="openingMenu">
        <h2>{heading}</h2>
        <p>Starts in hand with <b>{title(other)}</b>. {source}</p>
        {duplicate && <p>A second copy of {title(selected)} starts installed.</p>}
        {groups.filter(group => group.ids.length).map(({ label, ids }) => <section className="openingPick" key={label}>
          <small>{label}</small>
          <div>{ids.map(id => {
            const breaker = breakerSlot(h, id)
            const note = [installed.includes(id) && 'Also installed', fresh.includes(id) && 'New', breaker && breakerLabel(h, id), cards[id].cost + '₡'].filter(Boolean).join(' · ')
            return <HeistCard key={id} id={id} note={note}
              tip={hints[id]} selected={selected === id} select={() => { choose(id); show(false) }} />
          })}</div>
        </section>)}
      </section>
    </Modal>}
  </>
}

export function LeadPicker({ h, fresh, choose }: { h: Heist; fresh: boolean; choose: (id: string) => void }) {
  return <OpeningPicker h={h} lead selected={leadFor(h)} choose={choose} fresh={fresh ? h.loot.slice(-1) : []}
    groups={[{ label: 'Starting signature', ids: [h.signature] }, { label: 'Raid loot', ids: h.loot }]} />
}

export function Sideboard({ h, goal, gains, reset, save }: { h: Heist; goal: string; gains: ChoiceGain[]; reset: boolean; save: (list: string[]) => void }) {
  const [open, show] = useState(false)
  const additions = gains.flatMap(g => g.cards)
  const list = sideboardFor(h)
  const pick = list[0]
  const spares = spareBreakers(h)
  const kit = h.job !== 'hq' ? prepKit({ ...h, sideboard: presets(h).denial }) : undefined
  const installed = kit?.rig ?? rigFor(h)
  const available = spares.filter(id => !installed.includes(id) && !kit?.hand.includes(id))
  if (pinOnly(h)) {
    const groups = [
      { label: title(h.signature) + ' kit', ids: [...new Set(presets(h).signature)] },
      ...h.loot.map(id => ({ label: 'From ' + title(id), ids: kitFor(h, id).support })),
      { label: 'Icebreakers · Pay to install', ids: spares.filter(id => available.includes(id) || id === pick) },
    ]
    return <OpeningPicker h={h} selected={pick} groups={groups} fresh={additions} installed={installed}
      choose={id => save(openerFor(h, id))} />
  }
  const { engine, title: name } = runnerFor(h)
  const personal = engine && !list.includes(engine) && poolFor(h).includes(engine) ? engine : undefined
  const outgoing = list.find(id => spares.includes(id)) ?? pick
  const groups = [
    { label: 'In your sideboard', ids: [...new Set(list)] },
    { label: name + ' · Replace one ' + title(pick), ids: personal ? [personal] : [] },
    { label: 'Icebreakers · Replace one ' + title(outgoing), ids: available.filter(id => !list.includes(id)) },
  ]
  return <>
    <OpeningPicker h={h} selected={pick} groups={groups} fresh={additions} installed={installed} reset={reset} edit={() => show(true)}
      choose={id => save(id === personal ? [id, ...list.slice(1)] : list.includes(id) ? startWith(list, id) : pinSpare(h, id))} />
    {open && <Editor h={h} goal={goal} additions={additions} save={save} close={() => show(false)} />}
  </>
}
