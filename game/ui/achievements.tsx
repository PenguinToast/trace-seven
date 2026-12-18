import { useEffect, useId, useState, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { animationAchievements, type AnimationAchievement } from '../achievements.ts'
import { cards } from '../catalog.ts'
import { overdriveId } from '../heist/overdrive.ts'
import { systemIds, systems, type System } from '../heist/systems.ts'
import type { PlayerProfile } from './account/player.tsx'
import type { SessionFrame } from './Frame.tsx'
import { ChoiceGroup } from './ChoiceGroup.tsx'
import { Portrait, playmatStyle } from './account/Personalize.tsx'
import { Preview } from './cards/AnimationPicker.tsx'
import { CardGallery, collectedArt, EquipPrints, printChallenge, variant } from './heistArt.tsx'
import { Glyph } from './icons.tsx'
import { useLanguage } from './i18n/language.tsx'
import { Modal } from './shared.tsx'
import { Readout } from './table/Readout.tsx'
import './achievements.css'

const marks: Record<AnimationAchievement['id'], string> = {
  full_house: 'M21 18h22v28H21z M17 23l-6 2 6 18m30-20 6 2-6 18 M32 25l5 7-5 7-5-7z',
  all_in: 'M32 15a17 17 0 1 1-.01 0z M32 20a12 12 0 1 1-.01 0z M32 16v4m0 24v4M16 32h4m24 0h4 M36 26h-8v6h5a3 3 0 0 1 0 6h-5',
  bull_run: 'M16 36l10-11 9 7 13-13m-9 0h9v9M21 40v4m7-10v10m7-6v6m7-12v12',
  triple_lock: 'M32 17l15 8v14l-15 8-15-8V25z M32 25a7 7 0 1 1-.01 0z M32 17v8m6 10 9 4m-21-4-9 4 M32 30v4',
}

function Badge({ id }: { id: AnimationAchievement['id'] }) {
  return <svg className="achievementBadge" aria-hidden="true" viewBox="0 0 64 64" fill="none" stroke="currentColor">
    <path d="M32 2 59 17v30L32 62 5 47V17z" fill="currentColor" fillOpacity=".09" />
    <path d="M9 28v-9L32 6l23 13v9M9 36v9l23 13 23-13v-9" opacity=".55" />
    <path d={marks[id]} strokeWidth="2.2" strokeLinejoin="round" strokeLinecap="round" />
  </svg>
}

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

function Reward({ goal, profile, notice, state, open, select }: {
  goal: AnimationAchievement; profile: PlayerProfile; notice?: boolean
  state: Status; open: boolean; select: (key?: string) => void
}) {
  const { t, card } = useLanguage()
  const info = useId()
  const equipped = state === 'Equipped'
  const print = cards[goal.card]
  const rule = t(goal.description, { card: card(print).title }) + ' ' + t('Win the same match in Skirmish or multiplayer.')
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
    </button> : <Tile title={title} design={design} state={state} rule={rule} side={print.side}
      open={() => select(goal.id)}><Badge id={goal.id} /></Tile>}
    {open && createPortal(<Modal label={title} close={() => select()}>
      <section className={'rewardDetail ' + print.side}>
        <h2><Badge id={goal.id} />{title}</h2>
        <Preview id={goal.card} name={goal.design} />
        <div className="rewardInfo">
          <div role="status"><Mark state={state} /></div>
          <h3>{design}</h3>
          {(!notice || state === 'Locked') && <p>{rule}</p>}
          {state !== 'Locked' && (profile.canPersonalize ? <>
            <p>{t('Players and spectators see this when you play {card} in new matches.', { card: card(print).title })}</p>
            <button className={equipped ? 'bare' : 'primary'} onClick={() =>
              profile.setAppearance({ cardAnimations: { [goal.card]: equipped ? undefined : goal.design } })}>
              {t(equipped ? 'Use standard reveal' : 'Equip')}
            </button>
          </> : <p>{t('Create an account to equip your rewards.')}</p>)}
        </div>
      </section>
    </Modal>, document.body)}
  </>
}

function Tile({ title, design, side, state, rule, open, children }: {
  title: string; design?: string; side?: string; state: Status; rule: string; open: () => void; children: ReactNode
}) {
  const { t } = useLanguage()
  return <Readout className={'achievement ' + (side ?? '')} data-state={state}
    label={design ? title : title + ' · ' + t(state)} localizedLabel
    open={open} help={<>{design && <>{design} · {t(state)}<br /></>}{rule}</>}>
    <span className="rewardIcon">{children}<Glyph name={symbols[state]} /></span>
    <span className="rewardName"><strong>{title}</strong>{design && <span>{design}</span>}</span>
  </Readout>
}

function PrintReward({ profile, system, state, open, select }: {
  profile: PlayerProfile; system: System; state: Status; open: boolean; select: (key?: string) => void
}) {
  const { t } = useLanguage()
  const title = t(systems[system].name)
  const rule = t(printChallenge, { system: title })
  return <>
    <Tile title={title} state={state} rule={rule} open={() => select(overdriveId(system))}>
      <span className="printCrop"><img loading="lazy" alt="" src={variant(system, 'agenda')} /></span>
    </Tile>
    {open && createPortal(<Modal label={title} close={() => select()}>
      <section className="printDetail">
        <h2>{title}</h2>
        <CardGallery choice={profile} fixed={system} />
        {state !== 'Locked' && <p>{rule}</p>}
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
    onClick={() => nav.browseAchievements('animations')}>
    <Glyph name="trophy" />{t('Achievements')} <span>{earned}/{total}</span>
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
        <div aria-hidden="true"><i style={{ width: 100 * earned / total + '%' }} /></div>
      </div>
    </header>
    <ChoiceGroup className="rewardFilters pcModes" value={filter} role="group" aria-label={t('Filter achievements')}>
      {filters.map(f => <button key={f} aria-pressed={filter === f} disabled={!available(f)} onClick={() => {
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
  const names = animationAchievements.filter(a => ids.includes(a.id) && !owned.includes(a.id))
    .map(a => t(a.title)).join(' · ')
  const [visible, show] = useState(true)
  useEffect(() => {
    show(true)
    const timer = setTimeout(() => show(false), 4300)
    return () => clearTimeout(timer)
  }, [names])
  return names && visible ? <aside className="achievementPending" role="status">
    <Glyph name="trophy" /><span><strong>{names}</strong> · {t('Win this match to unlock')}</span>
  </aside> : null
}
