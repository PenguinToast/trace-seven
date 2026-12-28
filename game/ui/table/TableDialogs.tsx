import { findRig } from '../../engine/visitRig.ts'
import { decisionPrompt } from './prompts.ts'
import { ArchivesExit } from '../cards/ArchivesExit.ts'
import { cardLabel, title as originalTitle } from '../cards/names.ts'
import { catalogKey } from '../i18n/messages.ts'
import { pending } from '../disabled.ts'
import { useContext, useLayoutEffect, useState } from 'react'
import { createPortal } from 'react-dom'
import { accountTimingMatch } from '../../protocol.ts'
import { AccountStorage } from '../storage.ts'
import { PaceSetting } from '../SettingsHelp.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { Readout } from './Readout.tsx'
import { ChoiceInspector } from './ChoiceBadge.tsx'
import { TableHeader, TableOptions } from './TablePreferences.tsx'
import { TimingOptions } from './TimingOptions.tsx'
import { ReportButton } from '../BugReport.tsx'
import { Glyph } from '../icons.tsx'
import { QueuedOrder } from './Reaction.tsx'
import { CardChooser } from '../cards/CardChooser.tsx'
import { readingFace } from '../cards/cardStats.ts'
import { GripPayment } from './GripPayment.tsx'
import type { Face } from '../../types.ts'
import { cardAlias, cards } from '../../catalog.ts'
import { Modal, Details, richText, two } from '../shared.tsx'
import { exercise } from '../../story/course.ts'
import { MissionStory, Orders } from '../campaign/mission.tsx'
import { AbandonHeist, HeistObjective } from '../heist.tsx'
import { ChoiceAgenda, type Feedback } from './ChangeFeedback.tsx'
import { DamageFeedback } from './DamageFeedback.tsx'
import { DeckInspector } from './DeckInspector.tsx'
import { MatchLog } from './matchLog.tsx'
import { BoardCard } from './BoardCard.tsx'
import { earlyChoicePass } from './board.ts'
import { turnPassHelp } from './TurnShortcuts.tsx'
import { capitalize } from './presentation.ts'
import { ServerInstall } from './ServerInstall.tsx'
import { ConfirmRun } from './RunWarning.tsx'
import { InstallPreference } from './InstallPreference.tsx'
import { InstallPickActions } from './InstallPick.tsx'
import { MemoryDialog } from './ProgramInstall.tsx'
import { examples, ReadingButton } from './ReadingButton.tsx'
import { LessonText } from './LessonText.tsx'
import type { TableControls, TableProps } from './useTableControls.ts'
import { keyLabel, type TableShortcuts } from './useTableShortcuts.ts'
import { commandLabels } from './commandLabels.ts'

type Props = {
  match: Pick<TableProps, 'snap' | 'command' | 'chapter' | 'review' | 'waiting' | 'navigation' | 'editor' | 'puzzle'>
  controls: Pick<TableControls, 'board' | 'decision' | 'lesson' | 'options' | 'picker' | 'zone' | 'popup' | 'replace' | 'setReplace' | 'runPrompt' | 'busy' | 'covered' | 'motion' | 'opponentPace'>
}

function TimingDialog({ match, controls }: Props) {
  const { t } = useLanguage()
  const { waiting } = match
  const { busy } = controls
  const { v, open, pressed } = controls.board
  const saved = !!useContext(AccountStorage) && !match.editor && accountTimingMatch(match.snap.brief)
  const pass = earlyChoicePass(v)
  return (
    <Modal label={t('Timing')} close={() => open('')}>
      <h2>
        <Readout className="bare timingHelp" data-timing-help="scope" label="Timing"
          aria-label={t('{0} details', { 0: t('Timing') })}
          heading={saved ? t('Account') + ' · ' + t(catalogKey(capitalize(v.side))) : t('Timing')}
          help={saved ? 'Changes apply here and to new matches on this side. Other matches in progress, lessons and puzzles keep their own settings.'
            : match.editor ? 'Pause settings are recorded with the solution.' : 'Private settings · this match'}>
          {t('Timing')} <Glyph name="info" />
        </Readout>
      </h2>
      {pass && <button data-shortcut-command="timing-pass" disabled={controls.board.disabled} onClick={() => { open(''); pressed(pass.key) }}>
        {t('Pass priority')}
      </button>}
      {pass?.keepTurnPass && <button data-shortcut-command="keep" disabled={controls.board.disabled}
        title={turnPassHelp(v, t)}
        onClick={() => { open(''); pressed(pass.key, false, { keepTurnPass: true }) }}>
        {t('Keep my pass')}
      </button>}
      <TimingOptions view={v} disabled={pending(busy || waiting)} pressed={pressed} />
      <details>
        <summary>{t('How timing works')}</summary>
        <p>
          {t('Smart waits until a play is likely to matter, such as before an')} <LessonText>encounter or access</LessonText>{t('. To stop once at your next chance to act, select')} <b>{t('Pause next')}</b>{t('. When another player is choosing, your changes take effect after their current choice.')}
        </p>
        <p>
          {t('If able pauses for any legal play. Always pauses even with no plays. Pass skips the window, including')} <LessonText>rezzing, scoring and breaking ice</LessonText>.
        </p>
        <p>
          <LessonText>Strength boosts and stack setup</LessonText> {t('rarely need their own stop. Select a card at an open window to see its other plays. Smart remembers passes between opposing clicks until your plays change. During a full break it skips repeats of effects you decline.')}
        </p>
        <p>
          <LessonText>Facedown ice and cards in the attacked root get a Corp stop even when nothing can be rezzed.
          For an early rez or a special combo, set that window to If able before the run.</LessonText>
        </p>
        <p>
          {t('Smart orders simultaneous abilities when the order can’t affect play. You still choose targets and optional effects. Turn on Stop at all windows to choose every order yourself.')}
        </p>
        <p>
          {t('Both players must pass in succession to close a window. A')} <LessonText>click action</LessonText> {t('closes the combined menu.')}
        </p>
        <p>{t('Smart can show the next question while you still have priority. If your opponent acts, you can choose again.')}</p>
      </details>
      <button className="primary" onClick={() => open('')}>
        {t('Return to table')}
      </button>
    </Modal>
  )
}

// Both menus open the live table's confirmation. Settings has no command
// of its own and must not keep one after the player leaves the table.
function MatchExit({ match, controls }: Props) {
  const { t } = useLanguage()
  const header = useContext(TableHeader)
  const { snap, waiting } = match
  if (!match.command || match.editor || match.review || snap.spectator || controls.covered || snap.view.winner) return null
  function confirm(action: 'exit' | 'abandon') {
    if (header?.settingsSlot) header.settings(false)
    controls.board.open(action)
  }
  return <div className="row matchExit">
    <button aria-haspopup="dialog" disabled={pending(controls.busy || waiting)} onClick={() => confirm('exit')}>
      {t(snap.brief.heist ? 'Concede heist' : 'Concede')}
    </button>
    {snap.brief.heist && match.navigation?.afterAbandon &&
      <button aria-haspopup="dialog" disabled={pending(!!waiting)} onClick={() => confirm('abandon')}>{t('Abandon heist')}</button>}
  </div>
}

function MatchMenu({ match, controls, keyboard }: Props & { keyboard: TableShortcuts }) {
  const language = useLanguage()
  const { t } = language
  const { snap, command } = match
  const { brief: b } = snap
  const { v, open, pressed } = controls.board
  const { emptyPurge } = controls.board.menu
  const header = useContext(TableHeader)
  const [directLog, setLog] = useState(false)
  const [directTiming, setTiming] = useState(false)
  // Chat, a picker and some screen sizes hide the desk's usual links.
  // Check the actual controls while this menu is open, including on rotation.
  useLayoutEffect(() => {
    const table = controls.motion.table.current!
    const available = (selector: string) => [...table.querySelectorAll<HTMLButtonElement>(selector)]
      .some(button => !button.matches(':disabled, [aria-disabled=true]') && button.getClientRects().length > 0)
    const update = () => {
      setLog(available('.desk .logLink, .desk .compactLog'))
      setTiming(available('.desk .pauseTools .toolArrow'))
    }
    update()
    window.addEventListener('resize', update)
    return () => window.removeEventListener('resize', update)
  }, [controls])
  const { tutorial, setTutorial, coaching, scripted } = controls.lesson
  const navigation = controls.popup === 'menu' && match.navigation
  const close = () => open('')
  const log = () => open('log')
  const hintsKey = keyboard.binding('hints')
  const pace = controls.opponentPace
  if (snap.spectator) return <Modal menu={!snap.admin} label={t('Game menu')} close={close}>
    {match.navigation?.render(close, log)}
  </Modal>
  return (
    <Modal menu label={t(navigation ? 'Game menu' : 'Match')} close={close}>
      {navigation ? navigation.render(close, log) : (
        <div className="matchHeading">
          <h2>{t('Match')}</h2>
          {match.navigation?.report && <ReportButton open={() => { close(); match.navigation?.report?.() }} />}
        </div>
      )}
      {navigation && <h3>{t('Match controls')}</h3>}
      <div className="matchControls">
        {!navigation && <button aria-haspopup="dialog" onClick={() => {
          if (header) { close(); header.settings(true) }
          else open('table-settings')
        }}><Glyph name="settings" /> {t('Table settings')}</button>}
        {!navigation && !directLog && <button aria-haspopup="dialog" onClick={log}><Glyph name="log" /> {t('Match log')}</button>}
        {!directTiming && command && !v.winner && !scripted && v.stops && (
          <button aria-haspopup="dialog" disabled={pending(controls.busy || match.waiting || !!snap.rewind)}
            onClick={() => open('timing')}><Glyph name="pause" /> {t('Timing')}</button>
        )}
        {keyboard.live && keyboard.enabled && (
          <button className="keyToggle" aria-label={t('Show keyboard shortcuts')} aria-pressed={keyboard.hints}
            aria-keyshortcuts={hintsKey} onClick={() => { keyboard.toggle(); close() }}>
            {hintsKey ? <kbd>{keyLabel(hintsKey)}</kbd> : <Glyph name="grid" />} {t(keyboard.hints ? 'Hide keys' : 'Show keys')}
          </button>
        )}
      </div>
      {pace && snap.opponentSteps && command && !v.winner &&
        <PaceSetting id="opponent-pace" label={t('Opponent moves')}
          help={t('Wait after each opponent play. Choose Auto to keep playing without pauses.')}
          choices={['auto', 'step']} caption={choice => t(choice === 'auto' ? 'Auto' : 'Step by step')}
          value={snap.opponentSteps === 'auto' ? 'auto' : 'step'} select={choice => pace.set(choice === 'step')}
          busy={pace.busy || match.waiting || !!snap.rewind} />}
      {!v.stops && (
        <p>{t('This saved match uses the previous rules. New matches include individual timing controls.')}</p>
      )}
      {scripted && (
        <p>
          {t('The lesson sets your timing windows and how you pay. Choose Free play to control both.')}
        </p>
      )}
      {command && !v.winner && !scripted && !v.stops && (
        <label>
          <input type="checkbox" checked={!!v.manualWindows} onChange={() => pressed('windows')} /> {t('Stop at all windows')}
        </label>
      )}
      {coaching && (
        <label>
          <input type="checkbox" checked={tutorial} onChange={() => setTutorial(!tutorial)} />
          {t(b.runId === 'lessons' ? 'Show free play tips' : 'Show campaign tips')}
        </label>
      )}
      {b.chapter && b.runId !== 'lessons' && !v.mission && !b.fullGame && (
        <p>
          {t('This match started before story objectives were introduced. The usual Netrunner win conditions apply.')}
        </p>
      )}
      {emptyPurge && (
        <button data-kind="purge" data-empty-purge disabled={controls.board.disabled}
          title={t('No virus counters to remove or purge abilities to trigger.')}
          onClick={() => pressed(emptyPurge.key)}>
          {commandLabels(v, [emptyPurge], undefined, false, language)(emptyPurge).label}
        </button>
      )}
      <MatchExit match={match} controls={controls} />
    </Modal>
  )
}

export function TableDialogs({ match, controls, changes, keyboard }: Props & { changes: Feedback; keyboard: TableShortcuts }) {
  const { title, t, translate } = useLanguage()
  const header = useContext(TableHeader)
  const { snap, chapter, review, waiting } = match
  const lesson = exercise(snap.brief)
  const { brief: b } = snap
  const { popup, zone, setReplace, busy, covered } = controls
  const replace = controls.replace?.action
  const { v, open, inspect, actions, pressed } = controls.board
  const zoneTitle = !zone ? '' : typeof zone.title === 'string' ? t(catalogKey(zone.title)) : translate(zone.title)
  const { picking, picks, decisionId, eligible, showPicks, grip, closeGrip } = controls.picker
  const latest = changes.latest
  const receipts = picking && latest?.mode === 'live' && latest.step === (snap.step ?? b.revision)
    ? latest.rows : undefined
  const revealed = receipts?.flatMap(r => r.revealed ?? [])
  const result = receipts?.findLast(r => r.award || r.blockedSteal)
  // A host search can ask for a second, different title in the same grid.
  const hostSearch = picks && picks.items.every(({ a }) => a.pickPurpose === 'host' && a.pickByTitle)
  const prompt = decisionPrompt(v)
  const pickerKey = v.pickSteps ? 'steps/' + b.id
    : v.archivesQuote ? 'archives/' + controls.board.timeline
    : hostSearch ? [b.id, b.branch, 'host', JSON.stringify(prompt)].join('/') : decisionId
  const { signature } = controls.decision
  const focus = popup === 'readCard' ? controls.board.reading
    : popup === 'offerCard' ? picks?.items[0]?.face : controls.decision.focus
  const reading = controls.lesson.instruction?.reading
  const example = lesson && (reading?.card === focus?.id ? reading : examples.find(e => e.card === focus?.id))
  const card = (f: Face) =>
    <BoardCard key={f.uid} face={f} controls={controls.board} owner={zone?.side ?? zone?.discard} zone={zone} />
  return (
    <>
      {popup === 'free' && (
        <Modal close={() => open('')}>
          <h2>{t('Take over now?')}</h2>
          <p>
            {t('The step-by-step guidance ends here. You keep this board and choose your own moves. Your opponent starts choosing their moves too.')}
            {snap.openHands && ' ' + t('Their hand will be hidden.')}
          </p>
          {v.mission ? (
            <Orders chapter={{ mission: v.mission.id }} points={v[b.side].goal} lesson={!!lesson} />
          ) : (
            <p><LessonText values={{ goal: v[b.side].goal }}>{'Play to {goal} agenda points. The Corp can also win by dealing more damage than the Runner has cards in hand.'}</LessonText></p>
          )}
          <button className="primary" onClick={() => pressed('free-play')}>
            {t('Take over')}
          </button>
          <button className="bare" onClick={() => open('')}>
            {t('Stay in lesson')}
          </button>
        </Modal>
      )}
      {grip && !covered && (
        <GripPayment key={decisionId} board={controls.board} source={grip.source} breaker={grip.breaker}
          subs={grip.subs} close={closeGrip} keyboard={keyboard} />
      )}
      {picking && picks && !covered && (
        <CardChooser key={pickerKey} choices={picks} view={v} keyboard={keyboard}
          revealed={revealed} award={result?.award} pools={changes.pools} cardBacks={snap.cardBacks}
          signature={signature}
          feedback={<>
            <QueuedOrder board={controls.board} />
            {controls.motion.impact?.revision === b.revision && <DamageFeedback picker impact={controls.motion.impact} />}
            <ChoiceAgenda snap={snap} result={result} />
          </>}
          board={controls.board}
          draft={controls.board.selection}
          commit={controls.board.commitPicks}
          choose={a => pressed(a.key)} close={() => showPicks(false)} disabled={pending(busy || !!waiting)} />
      )}
      <ArchivesExit table={controls.motion.table} timeline={controls.board.timeline}
        step={snap.step ?? b.revision} quote={v.archivesQuote} />
      {(popup === 'rd' || popup === 'stack') && (
        <DeckInspector side={popup === 'rd' ? 'corp' : 'runner'} snap={snap} controls={controls.board} review={!!review} />
      )}
      {zone && !zone.standalone && (
        <Modal label={zoneTitle} close={() => inspect(undefined)} wide={zone.faces.length > (eligible?.size ? 6 : 5)}>
          <h2>{zoneTitle}</h2>
          <InstallPreference board={controls.board}
            actions={actions.filter(a => (a.fixedServer || a.programInstall) && zone.faces.some(f => f.uid === a.card))} />
          {zone.links ? (
            <ChoiceInspector group={controls.board.links.groups.get(zone.links)}
              read={detail => inspect({ ...zone, detail })} />
          ) : eligible?.size ? (
            <>
              <p>{prompt ? richText(translate(prompt)) : t('Available cards')}</p>
              <div className="pile eligible">{[...eligible].map(card)}</div>
              {v[zone.discard!].discard.length > eligible.size && (
                <>
                  <p>{t('Other discards')}</p>
                  <div className="pile">
                    {v[zone.discard!].discard.filter((f) => !eligible.has(f)).map(card)}
                  </div>
                </>
              )}
            </>
          ) : (
            <div className="pile" data-score-pile={zone.score}>{zone.faces.map(card)}</div>
          )}
        </Modal>
      )}
      {/* Open after the pile even when a shortcut mounts both at once. */}
      {zone?.detail && (
        <Modal menu close={() => inspect(zone.standalone ? undefined : { ...zone, detail: undefined })} wide>
          <Details card={cards[zone.detail.id || '']} face={zone.detail} />
        </Modal>
      )}
      {controls.runPrompt && <ConfirmRun prompt={controls.runPrompt} />}
      {replace?.serverInstall && (
        <ServerInstall
          key={decisionId + '/' + replace.key}
          action={replace}
          view={v}
          disabled={pending(busy || !!waiting || !!snap.rewind)}
          close={() => setReplace(undefined)}
          confirm={(trash) => pressed(replace.key, true, { trashInstalled: trash })}
        />
      )}
      {!replace?.serverInstall && !!replace?.replaces?.length && (
        <Modal close={() => setReplace(undefined)}>
          <h2>{t('Replace installed card?')}</h2>
          <p>
            {t('Installing')} {(replace.id && cardLabel(title({ id: replace.id }))) || (focus && cardLabel(title(focus))) || t('this card')} {t('will trash')} {replace.replaces.map(name => {
              const old = findRig(v, f => !!f.id && originalTitle(f) === name)
              return old ? cardLabel(title(old)) : translate(cardAlias(name))
            }).join(', ')}.
          </p>
          <div className="row">
            <button onClick={() => setReplace(undefined)}>{t('Cancel')}</button>
            <button className="primary" onClick={() => pressed(replace.key, true, controls.replace?.plan)}>
              {t('Replace and install')}
            </button>
          </div>
        </Modal>
      )}
      {popup === 'signature' && signature?.id && (
        <Modal menu close={() => open('')} wide>
          <Details card={cards[signature.id]} face={signature} />
        </Modal>
      )}
      {(popup === 'detail' || popup === 'readCard' || popup === 'offerCard') && focus && (
        <Modal menu label={cardLabel(title(readingFace(focus)))} close={() => open('')} wide>
          <Details card={cards[focus.id || '']} face={focus}
            actions={popup === 'offerCard' && picks?.offer === 'card' &&
              <InstallPickActions board={controls.board} action={picks.items[0].a} close={() => open('')} />}>
            {example && <ReadingButton lesson={example} />}
          </Details>
        </Modal>
      )}
      {popup === 'log' && (
        <MatchLog key={b.branch} detailed={controls.options.detailedLog} setDetailed={controls.options.setDetailedLog}
          timeMode={controls.options.timeMode} setTimeMode={controls.options.setTimeMode}
          log={changes.log} snap={snap} solver={match.puzzle?.position.side} replay={review?.playback} close={() => open('')} />
      )}
      {popup === 'abandon' && b.heist && match.navigation?.afterAbandon &&
        <AbandonHeist match={b} close={() => open('')} complete={match.navigation.afterAbandon} />}
      {popup === 'exit' && (
        <Modal close={() => open('')}>
          <h2>{t(b.heist ? 'End this heist?' : 'Concede this match?')}</h2>
          <p>{t(b.heist ? 'This records a loss and ends the whole heist.' : 'This records a loss.')}
            {b.heist && b.heist.loot.length > 0 && ' ' + t(b.heist.sites?.some(s => s.trial === s.loot)
              ? 'Trials expire at debrief. You can still keep one new kit if you took site loot.'
              : 'If you found new signatures, you can still keep one.')}
            {' '}{t(b.heist && snap.botError ? 'Your replay will be saved.' : 'Use the back arrow to leave and resume later.')}
          </p>
          <button disabled={pending(busy || waiting)} onClick={() => pressed('concede')}>{t(b.heist ? 'Concede heist' : 'Concede match')}</button>
        </Modal>
      )}
      {popup === 'timing' && <TimingDialog match={match} controls={controls} />}
      {popup === 'memory' && controls.board.memoryControls && <MemoryDialog board={controls.board} />}
      {popup === 'mission' && b.heist && <Modal close={() => open('')} label={t('Heist objective')}>
        <HeistObjective heist={b.heist} view={v} />
        <button className="primary" onClick={() => open('')}>{t('Return to table')}</button>
      </Modal>}
      {popup === 'mission' && (v.mission || (b.fullGame && chapter)) && (
        <Modal close={() => open('')}>
          <small className="chapter-label">
            {lesson ? t('Lesson goal') : t('Chapter') + ' ' + two(b.chapter!) + ' · ' + t(catalogKey(chapter?.title ?? b.title))}
          </small>
          {chapter && b.runId !== 'lessons' ? (
            <MissionStory chapter={chapter} />
          ) : (
            <h2>{t(catalogKey(lesson?.name ?? 'The Last Address'))}</h2>
          )}
          <Orders chapter={v.mission ? { mission: v.mission.id } : chapter!} points={v[b.side].goal} lesson={!!lesson} />
          {chapter && <p><b>{t('Chapter deck')}</b> · <LessonText>{chapter.strategy}</LessonText></p>}
          {!chapter && !lesson && <p>{t('This saved match from the previous campaign is available in free play.')}</p>}
          {!!v.mission?.targets.length && <p>{t('A gold diamond on a server shows where to work on this goal.')}</p>}
          {chapter && b.runId !== 'lessons' && (
            <details className="match-recap">
              <summary>{t('Story so far')}</summary>
              <p>{t(catalogKey(chapter.recap))}</p>
            </details>
          )}
          <button className="primary" onClick={() => open('')}>
            {t('Return to table')}
          </button>
        </Modal>
      )}
      {popup === 'table-settings' && <Modal label={t('Table settings')} close={() => open('')}>
        <h2>{t('Table settings')}</h2>
        <TableOptions shortcuts={() => open('shortcuts')} />
      </Modal>}
      {(popup === 'match' || popup === 'menu') && <MatchMenu match={match} controls={controls} keyboard={keyboard} />}
      {header?.settingsSlot && createPortal(<MatchExit match={match} controls={controls} />, header.settingsSlot)}
    </>
  )
}
