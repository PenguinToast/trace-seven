import { useEffect, useId, useState } from 'react'
import { createPortal } from 'react-dom'
import { animationAchievements, type AnimationAchievement } from '../achievements.ts'
import { cards } from '../catalog.ts'
import { overdriveId } from '../heist/overdrive.ts'
import { systemIds, systems, type System } from '../heist/systems.ts'
import type { PlayerProfile } from './account/player.tsx'
import type { SessionFrame } from './Frame.tsx'
import { ChoiceGroup } from './ChoiceGroup.tsx'
import { Portrait, playmatStyle } from './account/Personalize.tsx'
import { Preview, RevealSample } from './cards/AnimationPicker.tsx'
import { CardGallery, collectedArt, EquipPrints, variant } from './heistArt.tsx'
import { Glyph } from './icons.tsx'
import { useLanguage } from './i18n/language.tsx'
import { Modal } from './shared.tsx'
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

function Mark({ state }: { state: Status }) {
  const { t } = useLanguage()
  return <span className="rewardMark" data-state={state}>
    <Glyph name={state === 'Locked' ? 'lock' : state === 'Equipped' ? 'check' : 'trophy'} />{t(state)}
  </span>
}

function Reward({ goal, profile, compact }: {
  goal: AnimationAchievement; profile: PlayerProfile; compact?: boolean
}) {
  const { t, card } = useLanguage()
  const [open, show] = useState(false)
  const info = useId()
  const owned = profile.rewards.includes(goal.id)
  const equipped = profile.cardAnimations[goal.card] === goal.design
  const state = status(owned, equipped)
  const print = cards[goal.card]
  const rule = t(goal.description, { card: card(print).title })
  return <>
    <button className={'achievement ' + print.side} data-state={state}
      aria-label={t(goal.title)} aria-describedby={info} aria-haspopup="dialog"
      onClick={e => { e.currentTarget.focus({ preventScroll: true }); show(true) }}>
      {!compact && <span className="rewardArt"><RevealSample id={goal.card} name={goal.design} /></span>}
      <span className="rewardCopy" id={info}>
        <span className="rewardHeading"><Badge id={goal.id} /><strong>{t(goal.title)}</strong></span>
        {!compact && <span>{rule}</span>}
        <span className="achievementReward">
          <span>{t(goal.design)}</span><Mark state={state} /><Glyph name="chevron" />
        </span>
      </span>
    </button>
    {open && createPortal(<Modal label={t(goal.title)} close={() => show(false)}>
      <section className={'rewardDetail ' + print.side}>
        <h2><Badge id={goal.id} />{t(goal.title)}</h2>
        <Preview id={goal.card} name={goal.design} />
        <div className="rewardInfo">
          <div role="status"><Mark state={state} /></div>
          <h3>{t(goal.design)}</h3>
          {!owned ? <p>{rule} {t('Win the same match to unlock.')}</p>
            : profile.canPersonalize ? <>
            <p>{t('Players and spectators see this when you play {card} in new matches.', { card: card(print).title })}</p>
            <button className={equipped ? 'bare' : 'primary'} onClick={() =>
              profile.setAppearance({ cardAnimations: { [goal.card]: equipped ? undefined : goal.design } })}>
              {t(equipped ? 'Use standard reveal' : 'Equip')}
            </button>
          </> : <p>{t('Create an account to equip your rewards.')}</p>}
        </div>
      </section>
    </Modal>, document.body)}
  </>
}

function PrintRewards({ profile }: { profile: PlayerProfile }) {
  const { t } = useLanguage()
  const [opened, open] = useState<System>()
  const owned = collectedArt(profile.cardStyles)
  const ordered = [...owned, ...systemIds.filter(s => !owned.includes(s))]
  return <>
    <div className="printList">
      {ordered.map(system => {
        const id = overdriveId(system)
        const state = status(profile.cardStyles.unlocked.includes(id), profile.cardStyles.equipped.includes(id))
        const title = t(systems[system].name)
        return <button key={system} data-state={state} aria-haspopup="dialog" aria-label={title + ' · ' + t(state)}
          onClick={e => { e.currentTarget.focus({ preventScroll: true }); open(system) }}>
          <span className="printCrop"><img loading="lazy" alt="" src={variant(system, 'agenda')} /></span>
          <strong>{title}</strong>
          <Mark state={state} />
        </button>
      })}
    </div>
    {opened && createPortal(<Modal label={t(systems[opened].name)} close={() => open(undefined)}>
      <section className="printDetail">
        <h2>{t(systems[opened].name)}</h2>
        <CardGallery choice={profile} fixed={opened} />
      </section>
    </Modal>, document.body)}
  </>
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

export function Achievements({ frame: { profile, nav, conn }, heist }: { frame: SessionFrame; heist: boolean }) {
  const { t } = useLanguage()
  const { animations, art, earned, total } = progress(profile)
  const { banner, portrait } = profile.art
  return <section className="achievements">
    <header className="pcBanner achievementBanner" data-scene={banner} style={playmatStyle(banner)}>
      <div className="pcFrame"><div className="pcPortrait"><Portrait name={portrait} /></div></div>
      <div><span translate="no">@{conn.user}</span><h1>{t('Achievements')}</h1></div>
      <div className="achievementTotal" role="meter" aria-label={t('Unlocked')} aria-valuemin={0} aria-valuemax={total} aria-valuenow={earned}>
        <Glyph name="trophy" /><b>{earned}</b><span>/{total}</span>
        <div aria-hidden="true">{Array.from({ length: total }, (_, i) => <i key={i} data-earned={i < earned || undefined} />)}</div>
      </div>
    </header>
    <ChoiceGroup className="achievementTabs pcModes" value={heist} role="group" aria-label={t('Achievements')}>
      <button aria-label={t('Card animations')} aria-pressed={!heist} onClick={() => nav.browseAchievements('animations')}>
        {t('Card animations')} <b>{animations}/{animationAchievements.length}</b>
      </button>
      <button aria-label={t('Heist')} aria-pressed={heist} onClick={() => nav.browseAchievements('heist')}>
        {t('Heist')} · {t('Overdrive')} <b>{art}/{systemIds.length}</b>
      </button>
    </ChoiceGroup>
    <section className="pcBody">
      <div className="rewardGuide">
        <p>{t(heist ? 'Win the Security IV finale to earn Overdrive art for each system you bring as hardware. Without hardware, you earn the print for the site you skipped.'
          : 'Complete a challenge in Skirmish or multiplayer, then win that match.')}</p>
        {heist && <EquipPrints choice={profile} />}
      </div>
      {heist ? <PrintRewards profile={profile} /> : <div className="achievementList">
        {animationAchievements.map(goal => <Reward key={goal.id} goal={goal} profile={profile} />)}
      </div>}
    </section>
  </section>
}

export function AchievementAwards({ profile, ids }: { profile: PlayerProfile; ids: string[] }) {
  const { t } = useLanguage()
  const earned = animationAchievements.filter(goal => ids.includes(goal.id))
  if (!earned.length) return null
  return <section className="achievementNotice">
    <strong role="status">{t('Achievement unlocked')}</strong>
    {earned.map(goal => <Reward key={goal.id} goal={goal} profile={profile} compact />)}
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
