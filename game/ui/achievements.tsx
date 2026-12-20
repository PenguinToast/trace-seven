import type { LocalizedTitle } from './i18n/slots.ts'
import { visibleLimit } from './disabled.ts'
import { useEffect, useId, useState, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { animationAchievements, winReminder, type AnimationAchievement } from '../achievements.ts'
import { cards } from '../catalog.ts'
import { overdriveId } from '../heist/overdrive.ts'
import { systemId } from '../heist/physical.ts'
import { systemIds, type System } from '../heist/systems.ts'
import type { PlayerProfile } from './account/player.tsx'
import type { SessionFrame } from './Frame.tsx'
import { ChoiceGroup } from './ChoiceGroup.tsx'
import { Portrait, playmatStyle } from './account/Personalize.tsx'
import { Badge } from './cards/AchievementBadge.tsx'
import { Preview } from './cards/AnimationPicker.tsx'
import { CardGallery, collectedArt, EquipPrints, printChallenge, variant } from './heistArt.tsx'
import { Glyph } from './icons.tsx'
import { useLanguage } from './i18n/language.tsx'
import { paneBounds } from './paneBounds.ts'
import { SettingsHelp } from './SettingsHelp.tsx'
import { Modal } from './shared.tsx'
import { Readout } from './table/Readout.tsx'
import './achievements.css'

type Status = 'Locked' | 'Unlocked' | 'Equipped'
function status(owned: boolean, equipped: boolean): Status {
  return !owned ? 'Locked' : equipped ? 'Equipped' : 'Unlocked'
}

const symbols = { Locked: 'lock', Unlocked: 'trophy', Equipped: 'check' } as const
const filters = ['All', 'Locked', 'Unlocked', 'Equipped'] as const
type Filter = typeof filters[number]
function matches(filter: Filter, state: Status) {
  return filter === 'All' || filter === state || (filter === 'Unlocked' && state === 'Equipped')
}

function Mark({ state }: { state: Status }) {
  const { t } = useLanguage()
  return <span className="rewardMark" data-state={state}>
    <Glyph name={symbols[state]} />{t(state)}
  </span>
}

function animationStatus(profile: PlayerProfile, goal: AnimationAchievement) {
  return status(profile.rewards.includes(goal.id), profile.cardAnimations[goal.card] === goal.design)
}

function animationHelp(goal: AnimationAchievement) {
  if (goal.design === 'Blast radius')
    return 'In new matches, players and spectators see the flyby when the Runner can pay. The blast only appears if {card} does damage.'
  const { type } = cards[goal.card]
  if (goal.card === 'deep_dive') return 'Players and spectators see this when you play {card} or win with it in new matches.'
  if (type === 'agenda') return 'Players and spectators see this when you score {card} in new matches.'
  if (type === 'asset') return 'Players and spectators see this when you rez {card} in new matches.'
  if (type === 'hardware') return 'Players and spectators see this when you install {card} faceup in new matches.'
  return 'Players and spectators see this when you play {card} in new matches.'
}

function Reward({ goal, profile, notice, state, open, select }: {
  goal: AnimationAchievement; profile: PlayerProfile; notice?: boolean
  state: Status; open: boolean; select: (key?: string) => void
}) {
  const { t, card } = useLanguage()
  const info = useId()
  const canEquip = state !== 'Locked' && profile.canPersonalize
  const equipped = state === 'Equipped'
  const print = cards[goal.card]
  const name = card(print).title
  const challenge = t(goal.description, { card: name })
  const win = 'met' in goal ? t(winReminder) : undefined
  const title = t(goal.title), design = t(goal.design)
  return <>
    {notice ? <button className={'achievement ' + print.side} data-state={state}
      aria-label={title} aria-describedby={info} aria-haspopup="dialog"
      onClick={e => { e.currentTarget.focus({ preventScroll: true }); select(goal.id) }}>
      <span className="rewardCopy" id={info}>
        <span className="rewardHeading"><Badge id={goal.id} /><strong>{title}</strong></span>
        <span className="achievementReward">
          <span>{design}</span><Mark state={state} /><Glyph name="chevron" />
        </span>
      </span>
    </button> : <Tile title={title} design={design} state={state} card={name} art={print.art}
      challenge={challenge} condition={win} side={print.side}
      open={() => select(goal.id)}><Badge id={goal.id} /></Tile>}
    {open && createPortal(<Modal menu={!notice} label={title} close={() => select()}>
      <section className={'rewardDetail ' + print.side}>
        <h2><Badge id={goal.id} />{title}</h2>
        <Preview id={goal.card} name={goal.design} />
        <div className="rewardInfo">
          <header>
            <div className="settingName">
              <h3>{design}</h3>
              {canEquip && <SettingsHelp id={info} label={design} help={t(animationHelp(goal), { card: name })} />}
            </div>
            <span role="status"><Mark state={state} /></span>
          </header>
          {canEquip && <button className={equipped ? 'bare' : 'primary'} aria-describedby={info + '-note'} onClick={() =>
            profile.setAppearance({ cardAnimations: { [goal.card]: equipped ? undefined : goal.design } })}>
            {t(equipped ? 'Use standard reveal' : 'Equip')}
          </button>}
          {state !== 'Locked' && !canEquip && <p>{t('Create an account to equip your rewards.')}</p>}
          {(!notice || state === 'Locked') && <p className="rewardChallenge">{challenge} {win && <span>{win}</span>}</p>}
        </div>
      </section>
    </Modal>, document.body)}
  </>
}

// Keep the source tappable and the tip adjacent for hover. Favor the
// banner, blank margins and empty cells over covering neighboring rewards.
function placeReward(tip: HTMLElement, anchor: HTMLElement) {
  const rect = anchor.getBoundingClientRect()
  const pane = paneBounds(rect)
  // Chromium makes overflowing popovers a Tab stop. Keep focus on the
  // tile, where Readout handles arrow scrolling, Escape and activation.
  tip.tabIndex = -1
  tip.style.maxWidth = pane.right - pane.left + 'px'
  const width = tip.getBoundingClientRect().width
  const left = rect.left - width >= pane.left, right = rect.right + width <= pane.right
  const above = rect.top - pane.top, below = pane.bottom - rect.bottom
  tip.style.maxHeight = (left || right ? pane.bottom - pane.top : Math.max(above, below)) + 'px'
  const height = tip.getBoundingClientRect().height
  const centerOn = (x: number) => Math.max(pane.left, Math.min(pane.right - width, x - width / 2))
  const center = centerOn((rect.left + rect.right) / 2)
  const y = Math.max(pane.top, Math.min(pane.bottom - height, (rect.top + rect.bottom - height) / 2))
  const spots = []
  for (const x of [center, centerOn(rect.left), centerOn(rect.right)]) {
    if (above >= height - 1) spots.push({ x, y: rect.top - height })
    if (below >= height - 1) spots.push({ x, y: rect.bottom })
  }
  if (left) spots.push({ x: rect.left - width, y })
  if (right) spots.push({ x: rect.right, y })
  const tiles = Array.from(anchor.closest('.achievements')!.querySelectorAll('.achievement'), el => el.getBoundingClientRect())
  function overlap({ x, y }: { x: number; y: number }) {
    return tiles.reduce((area, tile) => area +
      Math.max(0, Math.min(x + width, tile.right) - Math.max(x, tile.left)) *
      Math.max(0, Math.min(y + height, tile.bottom) - Math.max(y, tile.top)), 0)
  }
  const ranked = spots.map(spot => ({ ...spot, area: overlap(spot) }))
  const best = ranked.sort((a, b) => a.area - b.area)[0] ?? { x: center, y }
  tip.style.left = best.x + 'px'
  tip.style.top = best.y + 'px'
}

function Tile({ title, design, side, state, card, art, challenge, condition, open, children }: {
  title: string; design?: string; side?: string; state: Status; card: LocalizedTitle; art: string
  challenge: string; condition?: string; open: () => void; children: ReactNode
}) {
  const { t } = useLanguage()
  return <Readout className={'achievement ' + (side ?? '')} data-state={state}
    label={design ? title : title + ' · ' + t(state)} localizedLabel
    open={open} placeTip={placeReward} heading={false} help={<span className={'rewardTip ' + (side ?? '')}>
      <span className="rewardTipHeading">
        <span className="printCrop"><img alt="" loading="lazy" src={art} /></span>
        <span>{design ? card : t('Overdrive')}<b>{design ?? card}</b></span>
        <Mark state={state} />
      </span>
      <span className="rewardTipRule">{challenge}</span>
      {condition && <span className="rewardTipCondition"><Glyph name={design ? 'trophy' : 'branch'} />{condition}</span>}
    </span>}>
    <span className="rewardIcon">{children}<Glyph name={symbols[state]} /></span>
    <span className="rewardName"><strong>{title}</strong>{design && <span>{design}</span>}</span>
  </Readout>
}

function PrintReward({ profile, system, state, open, select }: {
  profile: PlayerProfile; system: System; state: Status; open: boolean; select: (key?: string) => void
}) {
  const { t, card } = useLanguage()
  const title = card(cards[systemId(system, 'agenda')]).title
  const art = variant(system, 'agenda')
  return <>
    <Tile title={title} card={title} art={art} state={state} open={() => select(overdriveId(system))}
      challenge={t('Win the Security IV finale with {system} hardware.', { system: title })}
      condition={t('Or skip {system} and win with no hardware.', { system: title })}>
      <span className="printCrop"><img loading="lazy" alt="" src={art} /></span>
    </Tile>
    {open && createPortal(<Modal menu label={title} close={() => select()}>
      <section className="printDetail">
        <h2>{title}</h2>
        <CardGallery choice={profile} fixed={system} />
        {state !== 'Locked' && <p>{t(printChallenge, { system: title })}</p>}
      </section>
    </Modal>, document.body)}
  </>
}

function RewardGroup({ label, subtitle, earned, total, expanded, toggle, action, children }: {
  label: string; subtitle?: string; earned: number; total: number
  expanded: boolean; toggle: () => void; action?: ReactNode; children: ReactNode
}) {
  const id = useId()
  return <section className="rewardGroup">
    <header>
      <h2><button aria-expanded={expanded} aria-controls={id} aria-label={label} aria-describedby={id + '-count'}
        onClick={toggle}>
        <Glyph name="chevron" /><span>{label}{subtitle && ' · ' + subtitle}</span>
        <b id={id + '-count'}>{earned}/{total}</b>
      </button></h2>
      {expanded && action}
    </header>
    <div id={id} hidden={!expanded} onClickCapture={e => {
      // Safari doesn't focus a tapped button. Give the dialog a return target.
      if (e.target instanceof Element) e.target.closest<HTMLButtonElement>('button.achievement')?.focus({ preventScroll: true })
    }}>{expanded && children}</div>
  </section>
}

function progress(profile: PlayerProfile) {
  const animations = animationAchievements.filter(goal => profile.rewards.includes(goal.id)).length
  const art = collectedArt(profile.cardStyles).length
  return { animations, art, earned: animations + art, total: animationAchievements.length + systemIds.length }
}

export function AchievementLink({ frame: { profile, nav } }: { frame: SessionFrame }) {
  const { t } = useLanguage()
  const { earned, total } = progress(profile)
  return <button data-pc="achievements" className="achievementOpen" aria-label={t('Achievements')}
    aria-description={t('Unlocked') + ' ' + earned + '/' + total}
    onClick={() => nav.browseProfile('achievements')}>
    <Glyph name="trophy" /><span>{t('Achievements')} <b>{earned}/{total}</b></span>
  </button>
}

export function Achievements({ frame: { profile, conn }, heist }: { frame: SessionFrame; heist: boolean }) {
  const { t } = useLanguage()
  const { animations, art, earned, total } = progress(profile)
  const [selected, select] = useState<string>()
  const [filter, change] = useState<Filter>('All')
  const [showGoals, expandGoals] = useState(!heist)
  const [showPrints, expandPrints] = useState(true)
  const goals = animationAchievements.map(goal => ({ id: goal.id, goal, state: animationStatus(profile, goal) }))
  const prints = systemIds.map(system => {
    const id = overdriveId(system)
    return { system, id, state: status(profile.cardStyles.unlocked.includes(id), profile.cardStyles.equipped.includes(id)) }
  }).sort((a, b) => Number(a.state === 'Locked') - Number(b.state === 'Locked'))
  const entries = [...goals, ...prints]
  const available = (f: Filter) => entries.some(e => matches(f, e.state))
  // Keep an inspected reward mounted and focusable if it is unequipped.
  const opened = entries.find(e => e.id === selected)
  if (opened && !matches(filter, opened.state)) change(opened.state === 'Locked' ? 'All' : 'Unlocked')
  else if (filter !== 'All' && !available(filter)) change('All')
  const visibleGoals = goals.filter(e => matches(filter, e.state))
  const visiblePrints = prints.filter(e => matches(filter, e.state))
  const { banner, portrait } = profile.art
  return <section className="achievements">
    <header className="pcBanner achievementBanner" data-scene={banner} style={playmatStyle(banner)}>
      <div className="pcFrame"><div className="pcPortrait"><Portrait name={portrait} /></div></div>
      <div><span translate="no">@{conn.user}</span><h1>{t('Achievements')}</h1></div>
      <div className="achievementTotal" role="meter" aria-label={t('Unlocked')} aria-valuemin={0} aria-valuemax={total} aria-valuenow={earned}>
        <Glyph name="trophy" /><b>{earned}</b><span>/{total}</span>
        <div className="pcMeter" aria-hidden="true"><i style={{ transform: `scaleX(${earned / total})` }} /></div>
      </div>
    </header>
    <ChoiceGroup className="rewardFilters pcModes" value={filter} role="group" aria-label={t('Filter achievements')}>
      {filters.map(f => <button key={f} aria-pressed={filter === f} disabled={visibleLimit(!available(f), 'count')} onClick={() => {
        change(f)
        expandGoals(true)
        expandPrints(true)
      }}>
        {f !== 'All' && <Glyph name={symbols[f]} />}{t(f)}
      </button>)}
    </ChoiceGroup>
    <div className="pcBody">
      {visibleGoals.length > 0 && <RewardGroup label={t('Card animations')} earned={animations} total={goals.length}
        expanded={showGoals} toggle={() => expandGoals(!showGoals)}>
        <div className="achievementList">{visibleGoals.map(({ id, goal, state }) =>
          <Reward key={id} goal={goal} state={state} profile={profile} open={selected === id} select={select} />)}</div>
      </RewardGroup>}
      {visiblePrints.length > 0 && <RewardGroup label={t('Heist')} subtitle={t('Overdrive')} earned={art} total={prints.length}
        expanded={showPrints} toggle={() => expandPrints(!showPrints)}
        action={(filter === 'All' || filter === 'Unlocked') && <EquipPrints choice={profile} />}>
        <div className="printList">{visiblePrints.map(({ id, system, state }) =>
          <PrintReward key={id} system={system} state={state} profile={profile} open={selected === id} select={select} />)}</div>
      </RewardGroup>}
    </div>
  </section>
}

export function AchievementAwards({ profile, ids }: { profile: PlayerProfile; ids: string[] }) {
  const { t } = useLanguage()
  const [selected, select] = useState<string>()
  const earned = animationAchievements.filter(goal => ids.includes(goal.id))
  if (!earned.length) return null
  return <section className="achievementNotice">
    <strong role="status">{t('Achievement unlocked')}</strong>
    {earned.map(goal => <Reward key={goal.id} goal={goal} profile={profile} notice
      state={animationStatus(profile, goal)} open={selected === goal.id} select={select} />)}
  </section>
}

export function PendingAchievements({ ids, owned }: { ids: string[]; owned: string[] }) {
  const { t } = useLanguage()
  const groups = new Map<string, string[]>()
  for (const a of animationAchievements) if (ids.includes(a.id) && !owned.includes(a.id)) {
    const reminder = t('reminder' in a ? a.reminder : 'Win this match to unlock')
    const titles = groups.get(reminder) ?? []
    titles.push(t(a.title))
    groups.set(reminder, titles)
  }
  const names = [...groups.values()].flat().join(' · ')
  const [visible, show] = useState(true)
  useEffect(() => {
    show(true)
    const timer = setTimeout(() => show(false), 4300)
    return () => clearTimeout(timer)
  }, [names])
  return names && visible ? <aside className="achievementPending" role="status">
    <Glyph name="trophy" />
    <div>{[...groups].map(([reminder, titles]) =>
      <div key={reminder}><strong>{titles.join(' · ')}</strong> · {reminder}</div>)}</div>
  </aside> : null
}
