import { cardLabel } from './cards/names.ts'
import { catalogKey } from './i18n/messages.ts'
import { visibleLimit } from './disabled.ts'
import { useLanguage } from './i18n/language.tsx'
import { useCardArt } from './cards/artwork.ts'
import { RunnerRoster } from './heistRunners.tsx'
import { useLayoutEffect, useRef, useState } from 'react'
import { cards, deckStats } from '../catalog.ts'
import { responseFor } from '../heist/response.ts'
import { network } from '../heist/contacts.ts'
import { availablePresets, breakerSlot, guestCards, guestLimit, kitFor, nextUnlock, openerFor, pinOnly, loanPreset, personalFor, pinSpare, poolFor, presets, rigFor, runnerFor, sideboardFor, sideboardLimit, spareBreakers, startWith, validSideboard, type ChoiceGain } from '../heist/kits.ts'
import { DisabledButton } from './DisabledButton.tsx'
import { guestGoals } from '../heist/roster.ts'
import { leadFor, type Collection, type Heist, type RunnerKey } from '../heist/model.ts'
import { heistDeck, pinnedOpening, prepKit } from '../heist/rules.ts'
import { archiveGuard, planFor } from '../heist/plans.ts'
import { breakerTips, HeistCard, useHeistText } from './heistCards.tsx'
import { DeckList, factions } from './deckPicker.tsx'
import { currentMission, loanHelp } from './heistContracts.tsx'
import { Readout } from './table/Readout.tsx'
import { Glyph } from './icons.tsx'
import { Details, Modal, identityName } from './shared.tsx'
import { LessonText } from './table/LessonText.tsx'
import { keywordText } from './table/keywordText.tsx'
import { HeistTips } from './heistTips.tsx'
import './heistLoadout.css'

function Art({ id }: { id: string }) {
  const cardArt = useCardArt()
  return <span className="loadoutArt" style={{ backgroundImage: 'url(' + cardArt(cards[id].art) + ')' }} />
}

export function RunnerPicker({ h, runner, collection }: {
  h: Heist; runner: (id: RunnerKey) => void; collection: Collection
}) {
  const { t, names, runnerName } = useHeistText()
  const [open, show] = useState(false)
  const current = runnerFor(h)
  const fixed = !collection.attempts
  return <>
    <button className="heistSide" data-heist-slot="runner" aria-label={fixed ? names(t('Your Runner · Zahya')) : t('Choose Runner')} aria-description={t(catalogKey(current.summary))}
      aria-haspopup="dialog" onClick={() => show(true)}>
      <Art id={current.identity} />
      <span><small>{t(factions[cards[current.identity].faction])} {t('· Runner')}</small><strong key={current.identity}>{runnerName(current)}</strong></span>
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
  window_of_opportunity: 'Install and run. Derez a piece of ice',
  pennyshaver: 'Cash out credits from successful runs',
  virtuoso: 'Run your mark to reach HQ',
  eye_for_an_eye: 'HQ +1 access, take a tag. Trash from grip on access',
}
const presetName: Record<string, string> = { signature: 'Signature', faction: 'Faction', protection: 'Protect', denial: 'Deny', pressure: 'Pressure' }
const copies = (list: string[], id: string) => list.filter(item => item === id).length

function breakerLabel(h: Heist, id: string) {
  const base = breakerSlot(h, id)!
  return ['Barriers', 'Code gates', 'Sentries'][runnerFor(h).breakers.indexOf(base)]
}

export function DeckButton({ h, gains, save, complete }: {
  h: Heist; gains: ChoiceGain[]; save?: (list: string[]) => void; complete: boolean
}) {
  const { t } = useLanguage()
  const [open, show] = useState(false)
  const additions = gains.flatMap(g => g.cards)
  const edit = pinOnly(h) ? undefined : save
  const deck = complete ? heistDeck(h) : undefined
  if (!edit && !deck) return null
  return <>
    <button className="bare heistDeckButton" aria-haspopup="dialog" onClick={() => show(true)}>
      <Glyph name="deck" />{t('Deck')}{deck && ' · ' + deckStats(deck).size}
      {edit && !!additions.length && <b aria-label={t('{n} new choices', { n: additions.length })}>+{additions.length}</b>}
    </button>
    {open && (edit ? <Editor h={h} complete={complete} additions={additions} save={edit} close={() => show(false)} /> :
      deck && <Modal label={t('Deck')} close={() => show(false)}><DeckList deck={{ ...deck, name: t('Deck') }} /></Modal>)}
  </>
}

function Editor({ h, complete, additions, save, close }: { h: Heist; complete: boolean; additions: string[]; save: (list: string[]) => void; close: () => void }) {
  const { t, card: localize, cardName, kitName, runnerName, names } = useHeistText()
  const [list, setList] = useState(() => sideboardFor(h))
  const [inspected, inspect] = useState<string>()
  const [incoming, swap] = useState<string>()
  const [outgoing, replace] = useState<string>()
  const [view, setView] = useState(false)
  const [browse, setBrowse] = useState(false)
  const scroller = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    scroller.current?.scrollTo(0, 0)
  }, [incoming, outgoing])
  const deck = complete ? heistDeck({ ...h, sideboard: list }) : undefined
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
  const loanAction = t(list.length < 6 ? 'Add one' : 'Swap one')
  const limitReason = (id: string) => t('Copy limit reached for {card} ({n})', { card: cardName(id), n: sideboardLimit(id, h) })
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
    ...(h.lender ? [{ label: t('Loan') + ' · ' + network[h.lender].person, ids: [network[h.lender].card] }] : []),
    ...(h.suppliers?.length ? [{ label: t('City contacts · Any route · 1 copy each'), ids: h.suppliers.map(id => network[id].stock) }] : []),
    { label: t('Tactics'), ids: pool },
  ]
  function update(next: string[]) {
    swap(undefined)
    replace(undefined)
    setList(next)
  }
  // Replace the last copy so the first slot (opening pick) survives when possible.
  function remove(id: string, take = incoming) {
    const next = [...list]
    next.splice(list.lastIndexOf(id), 1, ...(take ? [take] : []))
    update(next)
  }
  const swapLabel = (id: string) => t('Swap out {card}', { card: cardName(id) })
  const pinLabel = t('Choose one to start with {card}.', { card: kitName(leadFor(h)) })
  return <Modal label={t('Deck')} close={close} wide>
    <div className="boardEditor">
      <header>
        <h2>{t('Deck')}{deck && ' · ' + deckStats(deck).size}</h2>
        {!incoming && !outgoing && pinnedOpening(h) && <HeistTips />}
      </header>
      <div className="boardPool" ref={scroller}>
        {outgoing ? <strong>{swapLabel(outgoing)}
          {list.lastIndexOf(outgoing) === 0 && ' · ' + t('Starts in hand')}</strong> :
          <section className="chosenSlots">
            <small>{t('Editable cards')} · {list.length}/6</small>
            <strong aria-live="polite">{incoming ?
              t(mustReplaceGuest ? 'Swap a guest for {card}' : 'Swap one for {card}', { card: cardName(incoming) }) :
              list.length ? pinLabel : t('Use + to add or swap.')}</strong>
            <div className="boardTargets" role="group" aria-label={t(incoming ? 'Replace one copy' : 'Support card')}>
              {active.map(id => <div key={id}>
                <button className="pinChoice" disabled={visibleLimit(!canReplace(id), 'selection')}
                  data-heist-tip={!incoming && pinnedOpening(h) && id === list[0] ? 'six' : undefined}
                  aria-label={incoming ? swapLabel(id) : t('Start with {card}', { card: cardName(id) })}
                  aria-pressed={incoming ? undefined : id === list[0]} onClick={() => incoming ? remove(id) : update(startWith(list, id))}>
                  <Art id={id} />
                  <strong>{copies(list, id)}× {cardName(id)}</strong>
                  {id === list[0] && <span><Glyph name="check" /> 1 {t('· In hand')}</span>}
                </button>
                {!incoming && <>
                  <button data-preview={cards[id].art} aria-label={t('Inspect') + ' ' + cardName(id)} aria-haspopup="dialog"
                    onClick={() => inspect(id)}><Glyph name="info" /></button>
                  <button aria-label={swapLabel(id)} onClick={() => replace(id)}>{t('Swap one')}</button>
                </>}
              </div>)}
            </div>
          </section>}
        {!incoming && !outgoing && loan && h.lender && loanId && <div className="boardLoan">
          <div>
            <strong><Readout className="bare loanTerm" label="Loan" help={loanHelp}>{t('Loan')}</Readout>
              {' · '}{network[h.lender].person} · {cardName(loanId)}</strong>
            {copies(list, loanId) >= sideboardLimit(loanId, h)
              ? <DisabledButton label={loanAction} reason={limitReason(loanId)}>{loanAction}</DisabledButton>
              : <button onClick={() => list.length < 6 ? update([...list, loanId]) : swap(loanId)}>{loanAction}</button>}
          </div>
          <div>
            <span>{t('Preset · Start with')} {cardName(loan.cards[0])}</span>
            <button aria-pressed={matches(loan.cards)} onClick={() => update(loan.cards)}>
              {t(matches(loan.cards) ? 'Loaded' : 'Replace all six')}
            </button>
          </div>
          <span><LessonText>{loan.plan}</LessonText></span>
          {cards[network[h.lender].card].subtypes.includes('console') &&
            (h.signature === 'swift' || h.loot.includes('swift')) && <span>{names(t('Uses Swift’s console slot.'))}</span>}
        </div>}
        {!incoming && !outgoing && <button className="boardBrowse" aria-expanded={browse} onClick={() => setBrowse(!browse)}>
          <span>{t('Available cards')}{!!additions.length && ' +' + additions.length} · {t('Presets')}</span><Glyph name="chevron" />
        </button>}
        {!incoming && !outgoing && browse && <>
          <div className="boardBrief">
            <strong>{t(catalogKey(mission.name))}</strong> · <LessonText>{mission.goal}</LessonText>
            {(plan || h.dossier?.ice) && <div>{t('Finale ·')} {[plan && t(plan.title) + ' · ' + t(plan.focus), h.dossier?.ice && t('Main ice') + ' · ' + t(h.dossier.ice) + ' (' + t('11 of 15') + ')'].filter(Boolean).join(' · ')}</div>}
            {archives && <div>
              <LessonText>{watch?.triggered && watch.target === 'hq' ? 'HQ gets the ice from Server 1' : 'HQ starts open'}</LessonText>
              {' · '}{archives.ice ? <><LessonText>Archives</LessonText> · {cardName(archives.ice)}</> : <LessonText>Archives · Ice</LessonText>}
            </div>}
            {!!rig.length && <div>{t('Installed ·')} {rig.map(cardName).join(' · ')}</div>}
          </div>
          <div className="boardIntro">{t('Use + to add or swap.')}{h.job !== 'hq' && ' ' + t('Your six cards carry over between jobs.')}</div>
          {next && <p className="boardNext">{t('At')} {next.count} {t('signatures ·')} {t(catalogKey(next.reward))}</p>}
          {!!h.guests?.length && !guests.length && <p className="boardNext">{t('Guest cards come from mastered Runners. Cards already in your kit appear only once.')}</p>}
          {recipes.length > 1 && <><small>{t('Presets')} · {t('Replace all six')}</small><div className="boardPresets" role="group" aria-label={t("Presets")}>
            {recipes.map(([key, ids]) => <button key={key}
              aria-pressed={matches(ids)}
              onClick={() => update(ids)}>{key === 'faction' && (h.edition ?? 0) >= 6 ? runnerName(runner) : t(catalogKey(presetName[key]))}</button>)}
          </div></>}
        </>}
        {!incoming && (outgoing || browse) && groups.filter(group => group.ids.some(id => groups.find(g => g.ids.includes(id)) === group)).map(group => <section key={group.label}>
          <div className="boardKit">
            <small>{group.label}</small>
            {!outgoing && 'lootKit' in group && group.lootKit && <button
              aria-label={t('Replace all six') + ' · ' + cardName(group.lootKit)}
              onClick={() => update(presets({ ...h, signature: group.lootKit! }).signature)}>
              {t('Fill all six')}
            </button>}
          </div>
          <div className="boardGroup">{group.ids.filter(id => groups.find(g => g.ids.includes(id)) === group).map(id => {
            const count = copies(list, id), card = localize(cards[id])
            const replaces = spares.includes(id) && carried && carried !== id ? carried : undefined
            const blocked = count >= sideboardLimit(id, h) ? limitReason(id)
              : spares.includes(id) && rig.includes(id) ? t('Already installed')
              : spares.includes(id) && guaranteed.includes(id) ? t('Already in hand') : undefined
            const title = cardLabel(card.title)
            const addLabel = replaces ? t('Replace {old} with {new}', { old: kitName(replaces), new: title }) : t('Add') + ' ' + title
            if (outgoing && (blocked || outgoing === id || (replaces && replaces !== outgoing) ||
                (guestFull(id) && !owners.has(outgoing)))) return null
            return <div className="boardRow" key={id} data-used={!!count || undefined}
              role="group" aria-label={title + ' · ' + count + '/' + sideboardLimit(id, h)}>
              <button aria-label={t('Inspect') + ' ' + title} data-preview={card.art} aria-haspopup="dialog" onClick={() => inspect(id)}>
                <Art id={id} />
                <span><strong>{title}{additions.includes(id) && <em className="boardAdded"> {t('· New')}</em>}</strong>
                  {owners.has(id) && owners.get(id) + ' · '}{card.subtypes.includes('console') && (h.signature === 'swift' || h.loot.includes('swift')) ? names(t('Uses Swift’s console slot'))
                    : card.subtypes.includes('console') && list.some(k => k !== id && cards[k].subtypes.includes('console'))
                      ? t('Only one console at a time')
                      : spares.includes(id) ? (rig.includes(id) ? t('Already installed') : guaranteed.includes(id) ? t('Already in hand') :
                        [t(catalogKey(breakerLabel(h, id))) + ' · ' + card.cost + '₡', replaces ? t('Replaces {card}', { card: kitName(replaces) }) : breakerTips[id] && t(catalogKey(breakerTips[id]))].filter(Boolean).join(' · ')) : hints[id] && keywordText(hints[id], undefined, true)}</span>
              </button>
              {outgoing ? <button className="boardSwap" onClick={() => remove(outgoing, id)}
                aria-label={t('Replace {old} with {new}', { old: kitName(outgoing), new: title })}>
                <Glyph name="swap" />
              </button> : <>
                <button aria-label={t('Remove') + ' ' + title} disabled={visibleLimit(!count, 'count')}
                  onClick={() => remove(id)}><Glyph name="minus" /></button>
                <span aria-label={count + ' ' + t('copies')}>{count}</span>
                {blocked ? <DisabledButton label={addLabel} reason={blocked}><Glyph name="plus" /></DisabledButton>
                  : <button aria-label={addLabel}
                    onClick={() => replaces ? update(list.map(card => card === replaces ? id : card))
                      : list.length < 6 && !guestFull(id) ? update([...list, id]) : swap(id)}>
                    <Glyph name="plus" /></button>}
              </>}
            </div>
          })}</div>
        </section>)}
      </div>
      <div className="boardSave">
        {incoming || outgoing ? <button onClick={() => update(list)}>{t('Cancel')}</button> : <>
          {deck && <button aria-haspopup="dialog" onClick={() => setView(true)}>{t('View deck')}</button>}
          <button className="primary" disabled={visibleLimit(!validSideboard(list, h), 'count')} onClick={() => { save(list); close() }}>
            {list.length === 6 ? t('Apply') : t('Add {n} more', { n: 6 - list.length })}
          </button>
        </>}
      </div>
      {view && deck && <Modal label={t('Deck')} close={() => setView(false)}><DeckList deck={{ ...deck, name: t('Deck') }} /></Modal>}
      {inspected && <Modal wide label={cardName(inspected)} close={() => inspect(undefined)}>
        <Details card={cards[inspected]} />
      </Modal>}
    </div>
  </Modal>
}

export function OpeningSlot({ kind, id, choose, badge, fixed }: {
  kind: 'signature' | 'lead' | 'support'; id: string; choose: () => void; badge?: string; fixed?: boolean
}) {
  const { t, kitName } = useHeistText()
  const label = kind === 'signature' ? (fixed ? 'Your signature' : 'Choose signature') : kind === 'lead' ? 'Lead card' : 'Support card'
  return <button className="openingButton" data-fixed={fixed || undefined} data-heist-slot={kind} aria-label={t(label)}
    data-heist-tip={kind === 'lead' ? 'lead' : undefined}
    aria-description={kitName(id) + ' · ' + t('Starts in hand')} aria-haspopup="dialog"
    onClick={e => { e.currentTarget.focus({ preventScroll: true }); choose() }}>
    <Art id={id} />
    <span className="openingName">
      <small>{t(kind === 'signature' ? 'Signature' : kind === 'lead' ? 'Lead' : 'Support')}{badge && <b> {badge}</b>}</small>
      <strong key={id}>{kitName(id)}</strong>
    </span>
    <Glyph name={fixed ? 'info' : 'chevron'} />
  </button>
}

type OpeningGroup = { label: string; ids: string[]; spares?: boolean }

// Choosing a lead only changes the guaranteed draw. A new support may
// replace a deck slot, so show the outgoing card before the player picks.
function OpeningPicker({ h, lead, selected, groups, choose, fresh, reset, installed = [], sparesFirst, closeSpares }: {
  h: Heist; lead?: boolean; selected: string; groups: OpeningGroup[]; choose: (id: string) => void
  fresh: string[]; reset?: boolean; installed?: string[]
  sparesFirst?: boolean; closeSpares?: () => void
}) {
  const { t, kitName } = useHeistText()
  const [open, show] = useState(false)
  function close() {
    show(false)
    if (sparesFirst) closeSpares?.()
  }
  const source = lead ? t('Your signature and loot stay in the deck.')
    : pinnedOpening(h) ? t('Both stay in hand on a redraw.') : ''
  const other = lead ? sideboardFor(h)[0] : leadFor(h)
  const duplicate = installed.includes(selected)
  const heading = t(lead ? 'Choose your lead' : 'Choose your support')
  return <>
    <OpeningSlot kind={lead ? 'lead' : 'support'} id={selected} choose={() => show(true)}
      badge={duplicate ? t('Also installed') : reset ? t('· Reset') :
        (lead || pinOnly(h)) && fresh.length ? '+' + fresh.length : undefined} />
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
            // On the first heist a support from loot or a spare can displace
            // one card. Returning to the original six restores that copy.
            const before = sideboardFor(h)
            const after = !lead && pinOnly(h) ? openerFor(h, id) : undefined
            const lost = after && before.find(x => copies(before, x) > copies(after, x))
            const note = [installed.includes(id) && t('Also installed'), fresh.includes(id) && t('New'),
              lost && t('Replace one {card}', { card: kitName(lost) }),
              breaker && t(catalogKey(breakerLabel(h, id))), cards[id].cost + '₡'].filter(Boolean).join(' · ')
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
  const { t, kitName, runnerName } = useHeistText()
  const additions = gains.flatMap(g => g.cards)
  const list = sideboardFor(h)
  const pick = list[0]
  const spares = spareBreakers(h)
  const kit = h.job !== 'hq' ? prepKit({ ...h, sideboard: presets(h).denial }) : undefined
  const installed = kit?.rig ?? rigFor(h)
  const available = spares.filter(id => !installed.includes(id) && !kit?.hand.includes(id))
  if (pinOnly(h)) {
    const groups = [
      { label: t('From {card}', { card: kitName(h.signature) }), ids: [...new Set(presets(h).signature)] },
      ...h.loot.map(id => ({ label: t('From {card}', { card: kitName(id) }), ids: kitFor(h, id).support })),
      { spares: true, label: t('Icebreakers · Pay to install'), ids: spares.filter(id => available.includes(id) || id === pick) },
    ]
    return <OpeningPicker h={h} selected={pick} groups={groups} fresh={additions} installed={installed} sparesFirst={sparesFirst} closeSpares={closeSpares}
      choose={id => save(openerFor(h, id))} />
  }
  const runner = runnerFor(h)
  const { engine } = runner
  const personal = engine && !list.includes(engine) && poolFor(h).includes(engine) ? engine : undefined
  const outgoing = list.find(id => spares.includes(id)) ?? pick
  const groups = [
    { label: t('Editable cards'), ids: [...new Set(list)] },
    { label: runnerName(runner) + ' · ' + t('Replace one {card}', { card: kitName(pick) }), ids: personal ? [personal] : [] },
    { spares: true, label: t('Icebreakers') + ' · ' + t('Replace one {card}', { card: kitName(outgoing) }), ids: available.filter(id => !list.includes(id)) },
  ]
  return <OpeningPicker h={h} selected={pick} groups={groups} fresh={additions} installed={installed} reset={reset}
    sparesFirst={sparesFirst} closeSpares={closeSpares}
    choose={id => save(id === personal ? [id, ...list.slice(1)] : list.includes(id) ? startWith(list, id) : pinSpare(h, id))} />
}
