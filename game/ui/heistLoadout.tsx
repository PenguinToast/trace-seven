import { useLanguage } from './i18n/language.tsx'
import { useCardArt } from './cards/artwork.ts'
import { RunnerRoster, runnerName } from './heistRunners.tsx'
import { useState } from 'react'
import { cards } from '../catalog.ts'
import { responseFor } from '../heist/response.ts'
import { network } from '../heist/contacts.ts'
import { availablePresets, breakerSlot, guestCards, guestLimit, kitFor, nextUnlock, openerFor, pinOnly, loanPreset, personalFor, pinSpare, poolFor, presets, rigFor, runnerFor, sideboardFor, sideboardLimit, spareBreakers, startWith, validSideboard, type ChoiceGain } from '../heist/kits.ts'
import { guestGoals } from '../heist/roster.ts'
import { leadFor, leadsFor, type Collection, type Heist, type RunnerKey } from '../heist/model.ts'
import { pinnedOpening, prepKit } from '../heist/rules.ts'
import { archiveGuard, planFor } from '../heist/plans.ts'
import { breakerTips, HeistCard, useHeistText } from './heistCards.tsx'
import { factions } from './deckPicker.tsx'
import { currentMission } from './heistContracts.tsx'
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
  const { t } = useLanguage()
  const [open, show] = useState(false)
  const current = runnerFor(h)
  const fixed = !collection.attempts
  return <>
    <button className="heistSide" data-heist-slot="runner" aria-label={t(fixed ? 'Your Runner · Zahya' : 'Choose Runner')} aria-description={t(current.summary)}
      aria-haspopup="dialog" onClick={() => show(true)}>
      <Art id={current.identity} />
      <span><small>{t(factions[cards[current.identity].faction])} {t('· Runner')}</small><strong key={current.identity}>{current.title}</strong></span>
      <Glyph name={fixed ? 'info' : 'swap'} />
    </button>
    {open && <RunnerRoster c={collection} current={h.runner ?? 'criminal'} close={() => show(false)}
      choose={fixed ? undefined : runner} />}
  </>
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

function Editor({ h, additions, save, close }: { h: Heist; additions: string[]; save: (list: string[]) => void; close: () => void }) {
  const { t, card: localize, cardName, kitName } = useHeistText()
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
  const mission = currentMission(h)
  const matches = (ids: string[]) => list[0] === ids[0] && list.length === ids.length &&
    active.every(id => copies(list, id) === copies(ids, id))
  const groups = [
    ...(spares.length ? [{ label: t('1 spare breaker · Pay to install'), ids: spares }] : []),
    ...[h.signature, ...h.loot].map(id => ({
      label: t(id === h.signature ? 'Signature' : 'Loot') + ' · ' + cardName(id),
      ids: kitFor(h, id).support,
      lootKit: id !== h.signature && h.sites ? id : undefined,
    })),
    { label: identityName(cardName(runner.identity)), ids: personalFor(h) },
    { label: t('Guest cards') + ' · ' + guestCount + '/' + limit + ' · ' + t((h.kitCount ?? 0) < guestGoals.all ? 'Mastered teammates' : 'Mastered Runners'),
      ids: guests.map(g => g.card) },
    ...(h.lender ? [{ label: t('Loan') + ' · ' + t(network[h.lender].name), ids: [network[h.lender].card] }] : []),
    ...(h.suppliers?.length ? [{ label: t('City contacts · Any route · 1 copy each'), ids: h.suppliers.map(id => network[id].stock) }] : []),
    { label: t('Tactics'), ids: pool },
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
  return <Modal label={t("Edit sideboard")} close={close} wide>
    <div className="boardEditor">
      <h2>{t('Sideboard')} <span aria-live="polite">{list.length}/6</span></h2>
      <div className="boardPool">
        <div className="boardBrief">
          <strong>{t(mission.name)}</strong> · {t(mission.goal)}
          {pinnedOpening(h) && <div>{t('Start with')} {kitName(leadFor(h))}{t(', one support card and three random cards.')}</div>}
          {(plan || h.dossier?.ice) && <div>{t('Finale ·')} {[plan && t(plan.title) + ' · ' + t(plan.focus), h.dossier?.ice && t('Main ice') + ' · ' + t(h.dossier.ice) + ' (' + t('11 of 15') + ')'].filter(Boolean).join(' · ')}</div>}
          {archives && <div>{t(watch?.triggered && watch.target === 'hq' ? 'HQ gets the Server 1 guard' : 'HQ starts open')} {t('· Archives')} {archives.ice ? '· ' + cardName(archives.ice) : t('guarded')}</div>}
          {!!rig.length && <div>{t('Installed ·')} {rig.map(cardName).join(' · ')}</div>}
        </div>
        <div className="boardIntro">{t('Use + to add or swap.')}{h.job !== 'hq' && ' ' + t('Your six cards carry over between jobs.')}</div>
        {next && <p className="boardNext">{t('At')} {next.count} {t('signatures ·')} {t(next.reward)}</p>}
        {!!h.guests?.length && !guests.length && <p className="boardNext">{t('Guest cards come from mastered Runners. Cards already in your kit appear only once.')}</p>}
        {recipes.length > 1 && <><small>{t('Fill all six slots')}</small><div className="boardPresets" role="group" aria-label={t("Presets")}>
          {recipes.map(([key, ids]) => <button key={key}
            aria-pressed={matches(ids)}
            onClick={() => update(ids)}>{t(key === 'faction' && (h.edition ?? 0) >= 6 ? runner.title : presetName[key])}</button>)}
        </div></>}
        {loan && h.lender && loanId && <div className="boardLoan">
          <div>
            <strong>{t(network[h.lender].name)} · {cardName(loanId)}</strong>
            <button disabled={copies(list, loanId) >= sideboardLimit(loanId, h)}
              aria-pressed={incoming === loanId}
              onClick={() => list.length < 6 ? update([...list, loanId]) : swap(incoming === loanId ? undefined : loanId)}>
              {t(list.length < 6 ? 'Add one' : 'Swap one')}
            </button>
          </div>
          <div>
            <span>{t('Preset · Start with')} {cardName(loan.cards[0])}</span>
            <button aria-pressed={matches(loan.cards)} onClick={() => update(loan.cards)}>
              {t(matches(loan.cards) ? 'Loaded' : 'Replace all six')}
            </button>
          </div>
          <span>{t(loan.plan)}</span>
          {cards[network[h.lender].card].subtypes.includes('console') &&
            (h.signature === 'swift' || h.loot.includes('swift')) && <span>{t('Uses Swift’s console slot.')}</span>}
        </div>}
        {groups.filter(group => group.ids.some(id => groups.find(g => g.ids.includes(id)) === group)).map(group => <section key={group.label}>
          <div className="boardKit">
            <small>{group.label}</small>
            {'lootKit' in group && group.lootKit && <button
              aria-label={t('Use {card} kit', { card: cardName(group.lootKit) })}
              onClick={() => update(presets({ ...h, signature: group.lootKit! }).signature)}>
              {t('Fill all six')}
            </button>}
          </div>
          <div className="boardGroup">{group.ids.filter(id => groups.find(g => g.ids.includes(id)) === group).map(id => {
            const count = copies(list, id), card = localize(cards[id])
            const replaces = spares.includes(id) && carried && carried !== id ? carried : undefined
            return <div className="boardRow" key={id} data-used={!!count || undefined}
              role="group" aria-label={card.title + ' · ' + count + '/' + sideboardLimit(id, h)}>
              <button aria-label={t('Inspect') + ' ' + card.title} data-preview={card.art} aria-haspopup="dialog" onClick={() => inspect(id)}>
                <Art id={id} />
                <span><strong>{card.title}{additions.includes(id) && <em className="boardAdded"> {t('· New')}</em>}</strong>
                  {owners.has(id) && owners.get(id) + ' · '}{card.subtypes.includes('console') && (h.signature === 'swift' || h.loot.includes('swift')) ? t('Uses Swift’s console slot')
                    : card.subtypes.includes('console') && list.some(k => k !== id && cards[k].subtypes.includes('console'))
                      ? t('Only one console at a time')
                      : spares.includes(id) ? (rig.includes(id) ? t('Already installed') : guaranteed.includes(id) ? t('Already in hand') :
                        [t(breakerLabel(h, id)) + ' · ' + card.cost + '₡', replaces ? t('Replaces {card}', { card: kitName(replaces) }) : breakerTips[id] && t(breakerTips[id])].filter(Boolean).join(' · ')) : hints[id] && t(hints[id])}</span>
              </button>
              <button aria-label={t(incoming ? 'Replace' : 'Remove') + ' ' + card.title} disabled={!count || !canReplace(id)}
                onClick={() => remove(id)}><Glyph name="minus" /></button>
              <span aria-label={count + ' ' + t('copies')}>{count}</span>
              <button aria-label={replaces ? t('Replace {old} with {new}', { old: kitName(replaces), new: card.title }) : t('Add') + ' ' + card.title} disabled={count >= sideboardLimit(id, h) || (spares.includes(id) && (rig.includes(id) || guaranteed.includes(id)))} aria-pressed={incoming === id}
                onClick={() => replaces ? update(list.map(card => card === replaces ? id : card))
                  : list.length < 6 && !guestFull(id) ? update([...list, id]) : swap(incoming === id ? undefined : id)}>
                <Glyph name="plus" /></button>
            </div>
          })}</div>
        </section>)}
      </div>
      <div className="boardSave">
        <div>
          <strong aria-live="polite">{incoming ? t(mustReplaceGuest ? 'Swap a guest for {card}' : 'Swap one for {card}', { card: cardName(incoming) }) : t(list.length ? 'Starting support' : 'Empty sideboard')}</strong>
          {incoming ? <button onClick={() => swap(undefined)}>{t('Cancel')}</button> :
            <button className="primary" disabled={!validSideboard(list, h)} onClick={() => { save(list); close() }}>
              {list.length === 6 ? t('Apply') : t('Add {n} more', { n: 6 - list.length })}
            </button>}
        </div>
        <div className="boardTargets" role="group" aria-label={t(incoming ? 'Replace one copy' : 'Starting support')}>
          {active.map(id => <button key={id} disabled={!canReplace(id)}
            aria-label={t(incoming ? 'Swap out {card}' : 'Start with {card}', { card: cardName(id) })}
            aria-pressed={incoming ? undefined : id === list[0]}
            onClick={() => incoming ? remove(id) : update(startWith(list, id))}>
            {!incoming && id === list[0] && <Glyph name="check" />}{copies(list, id)}× {cardName(id)}
          </button>)}
        </div>
      </div>
      {inspected && <Modal wide label={cardName(inspected)} close={() => inspect(undefined)}>
        <Details card={cards[inspected]} />
      </Modal>}
    </div>
  </Modal>
}

type OpeningGroup = { label: string; ids: string[]; spares?: boolean }

// Choosing a lead only changes the guaranteed draw. A new support may
// replace a deck slot, so show the outgoing card before the player picks.
function OpeningPicker({ h, lead, selected, groups, choose, fresh, reset, edit, installed = [], sparesFirst, closeSpares }: {
  h: Heist; lead?: boolean; selected: string; groups: OpeningGroup[]; choose: (id: string) => void
  fresh: string[]; reset?: boolean; edit?: () => void; installed?: string[]
  sparesFirst?: boolean; closeSpares?: () => void
}) {
  const { t, kitName } = useHeistText()
  const [open, show] = useState(false)
  function close() {
    show(false)
    if (sparesFirst) closeSpares?.()
  }
  const label = lead ? 'Lead card' : 'Support card'
  const source = lead ? t('Your signature stays {card}.', { card: kitName(h.signature) })
    : pinnedOpening(h) ? t('Both stay in hand on a redraw.') : ''
  const other = lead ? sideboardFor(h)[0] : leadFor(h)
  const added = fresh.length > 0
  const duplicate = installed.includes(selected)
  const heading = t(lead ? 'Choose your lead' : 'Choose your support')
  return <>
    <div className={'boardEntry' + (lead ? ' leadSlot' : !edit ? ' guidedPin' : '')} data-gains={added || undefined}>
      <button className="openingButton" data-heist-slot={lead ? 'lead' : 'support'} aria-label={t(label)} aria-description={kitName(selected) + ' · ' + t('Starts in hand')}
        aria-haspopup="dialog" onClick={e => { e.currentTarget.focus({ preventScroll: true }); show(true) }}>
        <Art id={selected} />
        <span className="openingName">
          <small>{duplicate ? <b>{t('Also installed')}</b> : <>{t(lead ? 'Lead' : 'Support')}
            {reset ? <b> {t('· Reset')}</b> : added && !edit ? <b> +{fresh.length}</b> : !lead && leadsFor(h).length === 1 && ' ' + t('· In hand')}</>}</small>
          <strong key={selected}>{kitName(selected)}</strong>
        </span>
        <Glyph name="chevron" />
      </button>
      {edit && <div className="manageBoard">
        <button aria-haspopup="dialog" onClick={edit}
          aria-label={t('Edit sideboard') + (added ? ' · ' + t('{n} new choices', { n: fresh.length }) : '')}>
          <Glyph name="edit" /><span>{t('Edit')}<span className="boardEditWord"> {t('sideboard')}</span>{added && <b> +{fresh.length}</b>}</span>
        </button>
      </div>}
    </div>
    {(open || sparesFirst) && <Modal wide label={heading} close={close}>
      <section className="openingMenu">
        <h2>{heading}</h2>
        <p>{t('Starts in hand with')} <b>{kitName(other)}</b>. {source}</p>
        {duplicate && <p>{t('A second copy of {kit} starts installed.', { kit: kitName(selected) })}</p>}
        {(sparesFirst ? [...groups.filter(g => g.spares), ...groups.filter(g => !g.spares)] : groups)
          .filter(group => group.ids.length).map(({ label, ids }) => <section className="openingPick" key={label}>
          <small>{label}</small>
          <div>{ids.map(id => {
            const breaker = breakerSlot(h, id)
            const note = [installed.includes(id) && t('Also installed'), fresh.includes(id) && t('New'), breaker && t(breakerLabel(h, id)), cards[id].cost + '₡'].filter(Boolean).join(' · ')
            return <HeistCard key={id} id={id} note={note} slot={lead ? 'lead' : 'support'}
              tipKey={hints[id]} selected={selected === id} select={() => { choose(id); close() }} />
          })}</div>
        </section>)}
      </section>
    </Modal>}
  </>
}

export function LeadPicker({ h, fresh, choose }: { h: Heist; fresh: boolean; choose: (id: string) => void }) {
  const { t } = useLanguage()
  return <OpeningPicker h={h} lead selected={leadFor(h)} choose={choose} fresh={fresh ? h.loot.slice(-1) : []}
    groups={[{ label: t('Starting signature'), ids: [h.signature] }, { label: t('Raid loot'), ids: h.loot }]} />
}

export function Sideboard({ h, gains, reset, save, sparesFirst, closeSpares }: {
  h: Heist; gains: ChoiceGain[]; reset: boolean; save: (list: string[]) => void
  sparesFirst: boolean; closeSpares: () => void
}) {
  const { t, kitName } = useHeistText()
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
      { label: t('{card} kit', { card: kitName(h.signature) }), ids: [...new Set(presets(h).signature)] },
      ...h.loot.map(id => ({ label: t('From {card}', { card: kitName(id) }), ids: kitFor(h, id).support })),
      { spares: true, label: t('Icebreakers · Pay to install'), ids: spares.filter(id => available.includes(id) || id === pick) },
    ]
    return <OpeningPicker h={h} selected={pick} groups={groups} fresh={additions} installed={installed} sparesFirst={sparesFirst} closeSpares={closeSpares}
      choose={id => save(openerFor(h, id))} />
  }
  const { engine, title: name } = runnerFor(h)
  const personal = engine && !list.includes(engine) && poolFor(h).includes(engine) ? engine : undefined
  const outgoing = list.find(id => spares.includes(id)) ?? pick
  const groups = [
    { label: t('In your sideboard'), ids: [...new Set(list)] },
    { label: name + ' · ' + t('Replace one {card}', { card: kitName(pick) }), ids: personal ? [personal] : [] },
    { spares: true, label: t('Icebreakers') + ' · ' + t('Replace one {card}', { card: kitName(outgoing) }), ids: available.filter(id => !list.includes(id)) },
  ]
  return <>
    <OpeningPicker h={h} selected={pick} groups={groups} fresh={additions} installed={installed} reset={reset} edit={() => show(true)}
      sparesFirst={sparesFirst} closeSpares={closeSpares}
      choose={id => save(id === personal ? [id, ...list.slice(1)] : list.includes(id) ? startWith(list, id) : pinSpare(h, id))} />
    {open && <Editor h={h} additions={additions} save={save} close={() => show(false)} />}
  </>
}
