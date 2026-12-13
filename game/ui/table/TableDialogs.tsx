import { useContext } from 'react'
import { accountTimingMatch } from '../../protocol.ts'
import { AccountStorage } from '../storage.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Readout } from './Readout.tsx'
import { ChoiceInspector } from './ChoiceBadge.tsx'
import { Select } from '../Select.tsx'
import { ReportButton } from '../BugReport.tsx'
import { Glyph } from '../icons.tsx'
import { QueuedOrder } from './Reaction.tsx'
import { CardChooser } from '../cards/CardChooser.tsx'
import { readingFace } from '../cards/cardStats.ts'
import { GripPayment } from './GripPayment.tsx'
import type { Face } from '../../types.ts'
import { cards } from '../../catalog.ts'
import { Modal, Details, richText, two } from '../shared.tsx'
import { exercise } from '../../story/course.ts'
import { MissionStory, Orders } from '../campaign/mission.tsx'
import { AbandonHeist, HeistObjective } from '../heist.tsx'
import { ChoiceAgenda, type Feedback } from './ChangeFeedback.tsx'
import { DamageFeedback } from './DamageFeedback.tsx'
import { DeckInspector } from './DeckInspector.tsx'
import { MatchLog } from './matchLog.tsx'
import { alwaysReviewPrograms, pauseSettings, stops, timingChoices, timingModes, type Stop, type TimingChoice } from '../../engine/timing.ts'
import { BoardCard } from './BoardCard.tsx'
import { earlyChoicePass } from './board.ts'
import { capitalize } from './presentation.ts'
import { HostInspector } from './HostInspector.tsx'
import { ServerInstall } from './ServerInstall.tsx'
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
  controls: Pick<TableControls, 'board' | 'decision' | 'lesson' | 'options' | 'picker' | 'popup' | 'replace' | 'setReplace' | 'busy' | 'covered' | 'motion'>
}

const windows = Object.keys(stops) as Stop[]
const runStart = windows.indexOf('initiation')
const windowGroups = { Turn: windows.slice(0, runStart), Run: windows.slice(runStart) }

const windowHelp = {
  'start-window': 'Before turn-start abilities resolve.',
  response: 'Before and after either player takes an action.',
  'end-window': 'After discarding to hand size, before the turn ends.',
  initiation: 'As the run starts, before the first approach.',
  'approach-ice': 'When the Corp can rez the ice being approached.',
  'encounter-ice': 'When the Runner can break subroutines.',
  movement: 'Before the Runner decides whether to jack out.',
  inward: 'After continuing, before approaching the next ice.',
  'approach-server': 'Before reaching the attacked server.',
} as const satisfies Record<Stop, string>

function PreferenceToggle({ match, controls, setting, compact }: Props & { setting: 'funding' | 'all'; compact?: boolean }) {
  const { t } = useLanguage()
  const { v, pressed } = controls.board
  if (setting === 'funding' && (!match.command || v.winner || controls.lesson.scripted ||
    (match.editor && v.side !== match.puzzle?.position.side))) return null
  const { label, key, field } = pauseSettings[setting]
  const help = setting === 'all'
    ? <>{t('Pause at every window and choose the order of simultaneous abilities.')}
        {v.manualWindows && <span>{t('Turn this off to use your saved settings below.')}</span>}</>
    : <>{v.side === 'runner'
        ? t('If your deck needs Stealth credits, you choose when to spend them. Otherwise, automatic payments favor credits on cards over your pool.')
        : t('Automatic payments favor recurring credits.')}
        {' '}{t('The game asks when the source matters. Turn this on to choose every split.')}</>
  const toggle = <label>
    <input type="checkbox" checked={!!v[field]} disabled={controls.busy || match.waiting}
      onChange={() => pressed(key)} />
    {compact ? t(label) : <span>{t(label)}<br /><small>{help}</small></span>}
  </label>
  return compact ? <div className="timingAll">
    {toggle}
    <Readout className="bare timingHelp" data-timing-help={setting} label={label}
      aria-label={t('{0} details', { 0: t(label) })} help={help}>
      <Glyph name="info" />
    </Readout>
  </div> : toggle
}

function TimingDialog({ match, controls }: Props) {
  const { t } = useLanguage()
  const { waiting } = match
  const { busy } = controls
  const { v, open, pressed } = controls.board
  const saved = !!useContext(AccountStorage) && !match.editor && accountTimingMatch(match.snap.brief)
  const pass = earlyChoicePass(v)
  const disabled = busy || waiting || v.manualWindows
  function option(id: TimingChoice) {
    const mode = v.stops?.[id] ?? 'smart'
    const name = t(timingChoices[id])
    const help = id === 'program-install'
      ? <>{t('Smart asks only when you need memory or request a review. Always asks whenever you could trash a program.')}
          <span>{alwaysReviewPrograms(v)
            ? t('Timing already reviews every install where you can trash programs.')
            : t('The memory meter’s “{0}” option applies once in this match.', { 0: t('Review next program install') })}</span></>
      : <>{t(windowHelp[id])}
          <span>{t('Smart pauses for likely plays. If able pauses for any legal play. Always pauses. Pass skips this window.')}</span></>
    return <div key={id} className="timingOption" data-mode={mode}>
      <Readout className="bare timingHelp" data-timing-help={id} label={name} localizedLabel
        aria-label={t('{0} details', { 0: name })} help={help} preferAbove>
        {name}
      </Readout>
      <Select aria-label={name} disabled={disabled} value={mode} onChange={e => pressed('stop/' + id + '/' + e.target.value)}>
        {Object.entries(timingModes(id)).map(([policy, label]) =>
          <option key={policy} value={policy}>{t(label)}</option>)}
      </Select>
    </div>
  }
  return (
    <Modal label={t('Timing')} close={() => open('')}>
      <h2>
        <Readout className="bare timingHelp" data-timing-help="scope" label="Timing"
          aria-label={t('{0} details', { 0: t('Timing') })}
          heading={saved ? t('Account') + ' · ' + t(capitalize(v.side)) : t('Timing')}
          help={saved ? 'Changes apply here and to new matches on this side. Other matches in progress, lessons and puzzles keep their own settings.'
            : match.editor ? 'Pause settings are recorded with the solution.' : 'Private settings · this match'}>
          {t('Timing')} <Glyph name="info" />
        </Readout>
      </h2>
      {pass && <button disabled={controls.board.disabled} onClick={() => { open(''); pressed(pass.key) }}>
        {t('Pass priority')}
      </button>}
      {pass?.keepTurnPass && <button disabled={controls.board.disabled}
        title={t('Pass now and at future {0} turn starts while the opportunity stays the same. Cancel at the table anytime.', { 0: t(capitalize(v.active)) })}
        onClick={() => { open(''); pressed(pass.key, false, { keepTurnPass: true }) }}>
        {t('Keep my pass')}
      </button>}
      <PreferenceToggle setting="all" match={match} controls={controls} compact />
      {match.editor && <PreferenceToggle setting="funding" match={match} controls={controls} compact />}
      {v.side === 'runner' && <fieldset className="timingGroup">
        <legend>{t('Program installs')}</legend>
        {option('program-install')}
      </fieldset>}
      {Object.entries(windowGroups).map(([group, ids]) =>
        <fieldset key={group} className="timingGroup">
          <legend>{t(group === 'Turn' ? 'Turn windows' : 'Run windows')}</legend>
          {ids.map(option)}
        </fieldset>
      )}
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

function SettingsDialog({ match, controls, keyboard }: Props & { keyboard: TableShortcuts }) {
  const language = useLanguage()
  const { t } = language
  const { snap, command } = match
  const { brief: b } = snap
  const { v, open, quick, pressed } = controls.board
  const { emptyPurge } = controls.board.menu
  const { setAdvice, setQuick, setStackCopies, setGroupRig } = controls.options
  const stacking = <>
    <label>
      <input type="checkbox" checked={controls.board.groupRig} onChange={e => setGroupRig(e.target.checked)} />
      {t('Group Runner cards by type')}
    </label>
    <label>
      <input type="checkbox" checked={controls.board.stackCopies} onChange={e => setStackCopies(e.target.checked)} />
      {t('Stack matching rig cards and undefended faceup remotes')}
    </label>
  </>
  const { tutorial, setTutorial, coaching, scripted } = controls.lesson
  const navigation = controls.popup === 'menu' && match.navigation
  const close = () => open('')
  const log = () => open('log')
  const hintsKey = keyboard.binding('hints')
  if (snap.spectator) return <Modal label={t('Game menu')} close={close}>{match.navigation?.render(close, log)}{stacking}</Modal>
  return (
    <Modal label={t(navigation ? 'Game menu' : 'Match')} close={close}>
      {navigation ? navigation.render(close, log) : (
        <div className="matchHeading">
          <h2>{t('Match')}</h2>
          {match.navigation?.report && <ReportButton open={() => { close(); match.navigation?.report?.() }} />}
        </div>
      )}
      {navigation && <h3>{t('Match controls')}</h3>}
      <div className="matchControls">
        {!navigation && <button aria-haspopup="dialog" onClick={log}><Glyph name="log" /> {t('Match log')}</button>}
        {command && !v.winner && !scripted && v.stops && (
          <button aria-haspopup="dialog" disabled={controls.busy || match.waiting || !!snap.rewind}
            onClick={() => open('timing')}><Glyph name="pause" /> {t('Timing')}</button>
        )}
        <button aria-haspopup="dialog" onClick={() => open('shortcuts')}><Glyph name="settings" /> {t('Keyboard shortcuts')}</button>
        {keyboard.live && keyboard.enabled && (
          <button className="keyToggle" aria-label={t('Show keyboard shortcuts')} aria-pressed={keyboard.hints}
            aria-keyshortcuts={hintsKey} onClick={() => { keyboard.toggle(); close() }}>
            {hintsKey ? <kbd>{keyLabel(hintsKey)}</kbd> : <Glyph name="grid" />} {t(keyboard.hints ? 'Hide keys' : 'Show keys')}
          </button>
        )}
      </div>
      <label>
        <input
          type="checkbox"
          checked={quick}
          onChange={() => {
            setAdvice(undefined)
            setQuick(!quick)
          }}
        />
        {t('One-click plays, abilities, rez, advance, score and full breaks')}
      </label>
      {stacking}
      {!v.stops && (
        <p>{t('This saved match uses the previous rules. New matches include individual timing controls.')}</p>
      )}
      {scripted && (
        <p>
          {t('While the lesson guides your moves, it also decides when to pause and how to pay. Choose Free play to make your own moves and change these settings.')}
        </p>
      )}
      <PreferenceToggle setting="funding" match={match} controls={controls} />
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
      {command && !v.winner && (
        <div className="row matchExit">
          <button disabled={!!snap.rewind} onClick={() => open('exit')}>
            {t(b.heist ? 'Concede heist' : 'Concede')}
          </button>
          {b.heist && match.navigation?.afterAbandon &&
            <button disabled={!!match.waiting} onClick={() => open('abandon')}>{t('Abandon heist')}</button>}
        </div>
      )}
    </Modal>
  )
}

export function TableDialogs({ match, controls, changes, keyboard }: Props & { changes: Feedback; keyboard: TableShortcuts }) {
  const { title, t, translate } = useLanguage()
  const { snap, chapter, review, waiting } = match
  const lesson = exercise(snap.brief)
  const { brief: b } = snap
  const { popup, setReplace, busy, covered } = controls
  const replace = controls.replace?.action
  const { v, open, zone, inspect, actions, pressed } = controls.board
  const zoneTitle = !zone ? '' : zone.host ? t('Hosted on {0}', { 0: title(zone.host) })
    : typeof zone.title === 'string' ? t(zone.title) : translate(zone.title)
  const { picking, picks, decisionId, eligible, showPicks, grip, closeGrip } = controls.picker
  const latest = changes.history[0]
  const revealed = picking && latest?.mode === 'live' && latest.step === (snap.step ?? b.revision)
    ? latest.rows.flatMap(r => r.revealed ?? []) : undefined
  // A host search can ask for a second, different title in the same grid.
  const hostSearch = picks && picks.items.every(({ a }) => a.pickPurpose === 'host' && a.pickByTitle)
  const pickerKey = v.pickSteps ? 'steps/' + b.id
    : hostSearch ? [b.id, b.branch, 'host', v.prompt].join('/') : decisionId
  const { signature } = controls.decision
  const focus = popup === 'readCard' ? controls.board.reading
    : popup === 'offerCard' ? picks?.items[0]?.face : controls.decision.focus
  const reading = controls.lesson.instruction?.reading
  const example = lesson && (reading?.card === focus?.id ? reading : examples.find(e => e.card === focus?.id))
  const card = (f: Face) =>
    <BoardCard key={f.uid} face={f} controls={controls.board} owner={zone?.side ?? zone?.discard} inZone />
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
            <p>{t('Play to')} {v[b.side].goal} {t('agenda points. The Corp can also win by dealing more damage than the Runner has cards in hand.')}</p>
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
        <GripPayment key={decisionId} board={controls.board} source={grip.source}
          subs={grip.subs} close={closeGrip} keyboard={keyboard} />
      )}
      {picking && picks && !covered && (
        <CardChooser key={pickerKey} choices={picks} view={v} keyboard={keyboard}
          revealed={revealed} cardBacks={snap.cardBacks}
          signature={signature}
          feedback={<>
            <QueuedOrder board={controls.board} />
            {controls.motion.impact?.revision === b.revision && <DamageFeedback picker impact={controls.motion.impact} />}
            <ChoiceAgenda snap={snap} changes={changes} />
          </>}
          board={controls.board}
          draft={controls.board.selection}
          commit={controls.board.commitPicks}
          choose={a => pressed(a.key)} close={() => showPicks(false)} disabled={busy || !!waiting} />
      )}
      {(popup === 'rd' || popup === 'stack') && (
        <DeckInspector side={popup === 'rd' ? 'corp' : 'runner'} snap={snap} controls={controls.board} review={!!review} />
      )}
      {zone && (
        <Modal label={zoneTitle} close={() => inspect(undefined)} wide={!zone.host && zone.faces.length > (eligible?.size ? 6 : 5)}>
          <h2>{zoneTitle}</h2>
          <InstallPreference board={controls.board}
            actions={actions.filter(a => (a.fixedServer || a.programInstall) && zone.faces.some(f => f.uid === a.card))} />
          {zone.links ? (
            <ChoiceInspector group={controls.board.links.groups.get(zone.links)}
              read={detail => inspect({ ...zone, detail })} />
          ) : zone.host ? (
            <HostInspector host={zone.host} controls={controls.board} />
          ) : eligible?.size ? (
            <>
              <p>{v.prompt ? richText(v.promptMessage ? translate(v.promptMessage) : v.prompt) : t('Available cards')}</p>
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
            <div className="pile">{zone.faces.map(card)}</div>
          )}
          {zone.detail && (
            <Modal close={() => inspect({ ...zone, detail: undefined })} wide>
              <Details card={cards[zone.detail.id || '']} face={zone.detail} />
            </Modal>
          )}
        </Modal>
      )}
      {replace?.serverInstall && actions.includes(replace) && (
        <ServerInstall
          key={decisionId + '/' + replace.key}
          action={replace}
          view={v}
          disabled={busy || !!waiting || !!snap.rewind}
          close={() => setReplace(undefined)}
          confirm={(trash) => pressed(replace.key, true, { trashInstalled: trash })}
        />
      )}
      {!replace?.serverInstall && !!replace?.replaces?.length && actions.includes(replace) && (
        <Modal close={() => setReplace(undefined)}>
          <h2>{t('Replace installed card?')}</h2>
          <p>
            {t('Installing')} {(replace.id && title({ id: replace.id })) || (focus && title(focus)) || t('this card')} {t('will trash')} {replace.replaces!.join(', ')}.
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
        <Modal close={() => open('')} wide>
          <Details card={cards[signature.id]} face={signature} />
        </Modal>
      )}
      {(popup === 'detail' || popup === 'readCard' || popup === 'offerCard') && focus && (
        <Modal label={title(readingFace(focus))} close={() => open('')} wide>
          <Details card={cards[focus.id || '']} face={focus}
            actions={popup === 'offerCard' && picks?.offer === 'card' &&
              <InstallPickActions board={controls.board} action={picks.items[0].a} close={() => open('')} />}>
            {example && <ReadingButton lesson={example} />}
          </Details>
        </Modal>
      )}
      {popup === 'log' && (
        <MatchLog key={b.branch} detailed={controls.options.detailedLog} setDetailed={controls.options.setDetailedLog}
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
          <button onClick={() => pressed('concede')}>{t(b.heist ? 'Concede heist' : 'Concede match')}</button>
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
            {lesson ? t('Lesson goal') : t('Chapter') + ' ' + two(b.chapter!) + ' · ' + t(chapter?.title ?? b.title)}
          </small>
          {chapter && b.runId !== 'lessons' ? (
            <MissionStory chapter={chapter} />
          ) : (
            <h2>{t(lesson?.name ?? 'The Last Address')}</h2>
          )}
          <Orders chapter={v.mission ? { mission: v.mission.id } : chapter!} points={v[b.side].goal} lesson={!!lesson} />
          {chapter && <p><b>{t('Chapter deck')}</b> · <LessonText>{chapter.strategy}</LessonText></p>}
          {!chapter && !lesson && <p>{t('This saved match from the previous campaign is available in free play.')}</p>}
          {!!v.mission?.targets.length && <p>{t('A gold diamond on a server shows where to work on this goal.')}</p>}
          {chapter && b.runId !== 'lessons' && (
            <details className="match-recap">
              <summary>{t('Story so far')}</summary>
              <p>{t(chapter.recap)}</p>
            </details>
          )}
          <button className="primary" onClick={() => open('')}>
            {t('Return to table')}
          </button>
        </Modal>
      )}
      {(popup === 'match' || popup === 'menu') && <SettingsDialog match={match} controls={controls} keyboard={keyboard} />}
    </>
  )
}
