import { cardLabel } from '../cards/names.ts'
import { display } from '../i18n/slots.ts'
import { english, serverName, type Message } from '../../engine/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useCardArt } from '../cards/artwork.ts'
import { cardStats } from '../cards/cardStats.ts'
import { CardTokens } from '../cards/CardTokens.tsx'
import { AbilityNotches, abilityLimitNote } from '../cards/AbilityLimits.tsx'
import { ChoiceBadge } from './ChoiceBadge.tsx'
import { useState } from 'react'
import { createPortal } from 'react-dom'
import { cards } from '../../catalog.ts'
import { Glyph } from '../icons.tsx'
import { Details, Modal } from '../shared.tsx'
import { displayKeywords } from './keywordText.tsx'
import { runReminder, runSourceFace } from './runReminder.ts'
import { runWarning } from './board.ts'
import type { View } from '../../types.ts'
import type { BoardControls } from './useTableControls.ts'
import { stageSeparator } from './presentation.ts'
import './relay.css'

type Props = { controls: BoardControls; stage: Message }

// The separators and linked terms form one caption. A translator can wrap
// any of its text nodes, so replace the caption as a unit when it changes.
function RunStage({ stage, showRun }: { stage: Message; showRun?: boolean }) {
  const language = useLanguage()
  const prefix = showRun ? language.t('Run') + stageSeparator : ''
  const text = language.translate(stage)
  return <span key={prefix + text}>
    {showRun && <><Glyph name="bolt" /> {prefix}</>}
    {displayKeywords(text, undefined, language, english(stage))}
  </span>
}

function Relay({ controls: { v, menu }, stage, source }: Props & { source: NonNullable<View['runSource']> }) {
  const language = useLanguage()
  const { card: localize, t, translate } = language
  const cardArt = useCardArt()
  const [detail, inspect] = useState(false)
  const card = localize(cards[source.id])
  const face = runSourceFace(v, source.uid)
  const limitNote = face && abilityLimitNote(face, t)
  const bank = face?.stealthCredit && card.type === 'event'
    ? cardStats(face, { language }).find(stat => stat.stealthCredit) : undefined
  const reminder = runReminder(v, source, face)
  const targets = v.run ? [] : v.servers.filter(s => {
    const a = menu.targets.get(s.id)
    return (a?.pickPurpose === 'run' && !runWarning(a)) || (a?.card === source.uid && a.runTargets?.includes(s.id))
  })
  const prompt = !targets.length ? t('Runner choosing a server') : targets.length <= 2
    ? t('Run {0}', { 0: display(language.list(targets.map(s => translate(serverName(s.label))), 'disjunction')) })
    : t(targets.length === v.servers.length ? 'Run any server' : 'Choose a server')
  return <>
    <small className="runphase relay" data-run-source={source.uid} data-choice-end={source.uid} data-tentative={!v.runSource && !v.run || undefined}>
      <span className="relayHeading">
        <button className="relaySource" data-preview={cardArt(card.art)} data-limit-note={limitNote} onClick={() => inspect(true)}
          aria-label={t('Inspect {0}', { 0: card.title })} aria-description={bank?.description ?? limitNote} aria-haspopup="dialog">
          <span className="relayArt" style={{ backgroundImage: `url("${cardArt(card.art)}")` }}>
            {bank && <CardTokens stats={[bank]} />}
            {face?.runLimits && <AbilityNotches face={face} />}
          </span>
          {cardLabel(card.title)}
        </button>
        <Glyph name="arrow" />
        {v.run ? <RunStage stage={stage} /> :
          <span className="relayTargets">
            <span>{prompt}</span>
            {targets.map(s => <span key={s.id} data-run-target={s.id}>{t('Run {0}', { 0: translate(serverName(s.label)) })}</span>)}
          </span>}
      </span>
      {reminder && <span className="relayEffect">{displayKeywords(translate(reminder), undefined, language, english(reminder))}</span>}
    </small>
    {!!targets.length && <svg className="relayAim" aria-hidden><path /></svg>}
    {detail && createPortal(<Modal label={cardLabel(card.title)} wide close={() => inspect(false)}>
      <Details card={card} face={face} />
    </Modal>, document.body)}
  </>
}

export function TurnRibbon({ controls, stage, handOnly }: Props & { handOnly: boolean }) {
  const language = useLanguage()
  const { t, translate } = language
  const { v, chosen, menu } = controls
  if (handOnly) return <div className={'divider ' + v.side}><small>{t('Your hand')}</small></div>
  const turn = v.phase === 'mulligan' ? t('Opening hands')
    : v.phase === 'start-window' || v.phase === 'end-window' ? translate(stage)
    : t(v.active === 'corp' ? 'Corp turn' : 'Runner turn') + (v.phase === 'action' || v.phase === 'choice' ? '' : stageSeparator + translate(stage))
  // A local selection can preview the run before payment. Only the
  // public projection supplies the source once the card is played.
  const source = v.run?.replacement?.source ?? v.runSource ?? (!v.run && chosen?.id &&
    Array.from(menu.targets.values()).some(a => a.card === chosen.uid && a.runTargets?.length)
    ? { uid: chosen.uid, id: chosen.id } : undefined)
  const rail = controls.links.groups.get('rail')
  const badge = <ChoiceBadge group={rail} controls={controls} />
  const ribbon = <div className={'divider ' + v.active}>
    <span className="turnRail" aria-hidden />
    {source && cards[source.id] ? <Relay key={source.uid} source={source} controls={controls} stage={stage} /> :
      <small className={v.run ? 'runphase' : ''}>
        {v.run
          ? <RunStage stage={stage} showRun={v.run.traversal !== null} />
          : <span className="turnTitle">{turn}</span>}
      </small>}
    <span className="turnRail" aria-hidden />
    {!rail?.named && badge}
  </div>
  // Reserve the turn ribbon for payment and run animations. A named
  // card can wrap beside it or move below it without covering the stage.
  return rail?.named ? <div className="declaration">{ribbon}{badge}</div> : ribbon
}
