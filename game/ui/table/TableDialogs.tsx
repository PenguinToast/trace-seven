import { useLanguage } from '../i18n/language.tsx'
import { ChoiceInspector } from './ChoiceBadge.tsx'
import { Select } from '../Select.tsx'
import { ReportButton } from '../BugReport.tsx'
import { Glyph } from '../icons.tsx'
import { QueuedOrder } from './Reaction.tsx'
import { CardChooser } from '../cards/CardChooser.tsx'
import type { Face } from '../../types.ts'
import { cards } from '../../catalog.ts'
import { Modal, Details, richText, two } from '../shared.tsx'
import { exercise } from '../../story/course.ts'
import { MissionStory, Orders } from '../campaign/mission.tsx'
import { AbandonHeist, HeistObjective } from '../heist.tsx'
import { ChoiceAgenda, CurrentResources, RecentChanges, type Feedback } from './ChangeFeedback.tsx'
import { DamageFeedback } from './DamageFeedback.tsx'
import { DeckInspector } from './DeckInspector.tsx'
import { MatchLog } from './matchLog.tsx'
import { stops, type Stop } from '../../engine/timing.ts'
import { BoardCard } from './BoardCard.tsx'
import { HostInspector } from './HostInspector.tsx'
import { ServerInstall } from './ServerInstall.tsx'
import { InstallPreference } from './InstallPreference.tsx'
import { examples, ReadingButton } from './ReadingButton.tsx'
import { LessonText } from './LessonText.tsx'
import type { TableControls, TableProps } from './useTableControls.ts'
import { keyLabel, type TableShortcuts } from './useTableShortcuts.ts'

type Props = {
  match: Pick<TableProps, 'snap' | 'command' | 'chapter' | 'review' | 'waiting' | 'navigation'>
  controls: Pick<TableControls, 'board' | 'decision' | 'lesson' | 'options' | 'picker' | 'popup' | 'replace' | 'setReplace' | 'busy' | 'covered' | 'motion'>
}

const windows = Object.keys(stops) as Stop[]
const runStart = windows.indexOf('initiation')
const windowGroups = { Turn: windows.slice(0, runStart), Run: windows.slice(runStart) }

function TimingDialog({ match, controls }: Props) {
  const { waiting } = match
  const { busy } = controls
  const { v, open, pressed } = controls.board
  return (
    <Modal label="Paid ability windows" close={() => open('')}>
      <small>Private settings · this match</small>
      <h2><LessonText>Paid ability windows</LessonText></h2>
      <p>
        Smart waits until a play is likely to matter, such as before an <LessonText>encounter or access</LessonText>.
        To stop once at your next chance to act, select <b>Pause next</b>.
        When another player is choosing, your changes take effect after their current choice.
      </p>
      <p>
        If able pauses for any legal play. Always pauses even with no plays. Pass skips the window,
        including <LessonText>rezzing, scoring and breaking ice</LessonText>.
      </p>
      <details>
        <summary>What does Smart skip?</summary>
        <p>
          <LessonText>Strength boosts and stack setup</LessonText> rarely need their own stop. Select a card at an open window
          to see its other plays. Smart remembers passes between opposing clicks until your plays
          change. During a full break it skips repeats of effects you decline.
        </p>
        <p>
          <LessonText>Facedown ice and cards in the attacked root get a Corp stop even when nothing can be rezzed.
          For an early rez or a special combo, set that window to If able before the run.</LessonText>
        </p>
        <p>
          Smart orders simultaneous abilities when the order can’t affect play. You still choose
          targets and optional effects. Turn on Stop at all windows to choose every order yourself.
        </p>
      </details>
      <label>
        <input
          type="checkbox"
          checked={!!v.manualWindows}
          disabled={busy || waiting}
          onChange={() => pressed('windows')}
        />{' '}
        Stop at all windows
      </label>
      {v.manualWindows && <p>Turn this off to use your saved settings below.</p>}
      {Object.entries(windowGroups).map(([group, ids]) =>
        <fieldset key={group} className="timingGroup" disabled={busy || waiting || v.manualWindows}>
          <legend>{group} windows</legend>
          {ids.map(id => {
            const mode = v.stops?.[id] ?? 'smart'
            return <label key={id} className="timingOption" data-mode={mode}>
              <span>{stops[id]}</span>
              <Select aria-label={stops[id]} value={mode} onChange={e => pressed('stop/' + id + '/' + e.target.value)}>
                <option value="smart">Smart</option>
                <option value="able">If able</option>
                <option value="always">Always</option>
                <option value="pass">Pass</option>
              </Select>
            </label>
          })}
        </fieldset>
      )}
      <p>
        Both players must pass in succession to close a window. A <LessonText>click action</LessonText> closes the combined menu.
        <LessonText> Interrupts, access decisions and jack out</LessonText> have separate prompts.
      </p>
      <button className="primary" onClick={() => open('')}>
        Return to table
      </button>
    </Modal>
  )
}

function SettingsDialog({ match, controls, keyboard }: Props & { keyboard: TableShortcuts }) {
  const { t } = useLanguage()
  const { snap, command } = match
  const { brief: b } = snap
  const { v, open, quick, pressed } = controls.board
  const { setAdvice, setQuick, setStackCopies } = controls.options
  const stacking = (
    <label>
      <input type="checkbox" checked={controls.board.stackCopies} onChange={e => setStackCopies(e.target.checked)} />
      Stack matching rig cards and undefended faceup remotes
    </label>
  )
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
          <button className="keyToggle" aria-label="Show keyboard shortcuts" aria-pressed={keyboard.hints}
            aria-keyshortcuts={hintsKey} onClick={() => { keyboard.toggle(); close() }}>
            {hintsKey ? <kbd>{keyLabel(hintsKey)}</kbd> : <Glyph name="grid" />} {keyboard.hints ? 'Hide keys' : 'Show keys'}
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
        One-click plays, abilities, rez, advance, score and full breaks
      </label>
      {stacking}
      {!v.stops && (
        <p>This saved match uses the previous rules. New matches include individual timing controls.</p>
      )}
      {scripted && (
        <p>
          While the lesson guides your moves, it also decides when to pause and how to pay.
          Choose Free play to make your own moves and change these settings.
        </p>
      )}
      {command && !v.winner && !scripted && (
        <label>
          <input type="checkbox" checked={!!v.manualFunding} onChange={() => pressed('funding')} />
          <span>Choose credit sources manually<br />
            <small>Automatic payments use {v.side === 'runner' ? 'run credits, then the run event and other eligible cards' : 'eligible cards'} before your pool.</small>
          </span>
        </label>
      )}
      {command && !v.winner && !scripted && !v.stops && (
        <label>
          <input type="checkbox" checked={!!v.manualWindows} onChange={() => pressed('windows')} /> Stop
          at all windows
        </label>
      )}
      {coaching && (
        <label>
          <input type="checkbox" checked={tutorial} onChange={() => setTutorial(!tutorial)} />
          {b.runId === 'lessons' ? 'Show free play tips' : 'Show campaign tips'}
        </label>
      )}
      {b.chapter && b.runId !== 'lessons' && !v.mission && !b.fullGame && (
        <p>
          This match started before story objectives were introduced. The usual Netrunner win conditions
          apply.
        </p>
      )}
      {command && !v.winner && (
        <div className="row matchExit">
          <button disabled={!!snap.rewind} onClick={() => open('exit')}>
            {b.heist ? 'Concede heist' : 'Concede'}
          </button>
          {b.heist && match.navigation?.afterAbandon &&
            <button disabled={!!match.waiting} onClick={() => open('abandon')}>Abandon heist</button>}
        </div>
      )}
    </Modal>
  )
}

export function TableDialogs({ match, controls, changes, keyboard }: Props & { changes: Feedback; keyboard: TableShortcuts }) {
  const { title } = useLanguage()
  const { snap, chapter, review, waiting } = match
  const lesson = exercise(snap.brief)
  const { brief: b } = snap
  const { popup, replace, setReplace, busy, covered } = controls
  const { v, open, zone, inspect, actions, pressed, editInstall, setEditInstall } = controls.board
  const { picking, picks, decisionId, eligible, showPicks } = controls.picker
  const latest = changes.history[0]
  const revealed = picking && latest?.mode === 'live' && latest.step === (snap.step ?? b.revision)
    ? latest.rows.flatMap(r => r.revealed ?? []) : undefined
  // A host search can ask for a second, different title in the same grid.
  const hostSearch = picks && picks.items.every(({ a }) => a.pickPurpose === 'host' && a.pickByTitle)
  const pickerKey = v.pickSteps ? 'steps/' + b.id
    : hostSearch ? [b.id, b.branch, 'host', v.prompt].join('/') : decisionId
  const { focus, signature } = controls.decision
  const reading = controls.lesson.instruction?.reading
  const example = lesson && (reading?.card === focus?.id ? reading : examples.find(e => e.card === focus?.id))
  const card = (f: Face) =>
    <BoardCard key={f.uid} face={f} controls={controls.board} owner={zone?.side ?? zone?.discard} inZone />
  return (
    <>
      {popup === 'changes' && <RecentChanges changes={changes} close={() => open('')} />}
      {popup === 'free' && (
        <Modal close={() => open('')}>
          <h2>Take over now?</h2>
          <p>
            The step-by-step guidance ends here. You keep this board and choose your own moves.
            Your opponent starts choosing their moves too.
            {snap.openHands && ' Their hand will be hidden.'}
          </p>
          {v.mission ? (
            <Orders chapter={{ mission: v.mission.id }} points={v[b.side].goal} lesson={!!lesson} />
          ) : (
            <p>Play to {v[b.side].goal} agenda points. The Corp can also win by dealing more damage than the Runner has cards in hand.</p>
          )}
          <button className="primary" onClick={() => pressed('free-play')}>
            Take over
          </button>
          <button className="bare" onClick={() => open('')}>
            Stay in lesson
          </button>
        </Modal>
      )}
      {picking && picks && !covered && (
        <CardChooser key={pickerKey} choices={picks} view={v} keyboard={keyboard}
          revealed={revealed} cardBacks={snap.cardBacks}
          signature={signature}
          agenda={signature && <ChoiceAgenda snap={snap} changes={changes} />}
          feedback={<>
            <QueuedOrder board={controls.board} />
            {controls.motion.impact?.revision === b.revision && <DamageFeedback picker impact={controls.motion.impact} />}
            {!signature && <ChoiceAgenda snap={snap} changes={changes} />}
            <CurrentResources view={v} />
          </>}
          editInstall={editInstall} setEditInstall={setEditInstall}
          draft={controls.board.selection}
          commit={pickKeys => pressed(pickKeys[0], false, { pickKeys })}
          choose={a => pressed(a.key)} close={() => showPicks(false)} disabled={busy || !!waiting} />
      )}
      {(popup === 'rd' || popup === 'stack') && (
        <DeckInspector side={popup === 'rd' ? 'corp' : 'runner'} snap={snap} controls={controls.board} />
      )}
      {zone && (
        <Modal label={zone.title} close={() => inspect(undefined)} wide={!zone.host && zone.faces.length > (eligible?.size ? 6 : 5)}>
          <h2>{zone.title}</h2>
          <InstallPreference view={v} editInstall={editInstall} setEditInstall={setEditInstall}
            actions={actions.filter((a) => a.fixedServer && zone.faces.some((f) => f.uid === a.card))} />
          {zone.links ? (
            <ChoiceInspector group={controls.board.links.groups.get(zone.links)}
              read={detail => inspect({ ...zone, detail })} />
          ) : zone.host ? (
            <HostInspector host={zone.host} controls={controls.board} />
          ) : eligible?.size ? (
            <>
              <p>{v.prompt ? richText(v.prompt) : 'Available cards'}</p>
              <div className="pile eligible">{[...eligible].map(card)}</div>
              {v[zone.discard!].discard.length > eligible.size && (
                <>
                  <p>Other discards</p>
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
          <h2>Replace installed card?</h2>
          <p>
            Installing {(replace.id && title({ id: replace.id })) || (focus && title(focus)) || 'this card'} will trash {replace.replaces!.join(', ')}.
          </p>
          <div className="row">
            <button onClick={() => setReplace(undefined)}>Cancel</button>
            <button className="primary" onClick={() => pressed(replace.key, true)}>
              Replace and install
            </button>
          </div>
        </Modal>
      )}
      {popup === 'signature' && signature?.id && (
        <Modal close={() => open('')} wide>
          <Details card={cards[signature.id]} face={signature} />
        </Modal>
      )}
      {popup === 'detail' && focus && (
        <Modal label={title(focus)} close={() => open('')} wide>
          <Details card={cards[focus.id || '']} face={focus}>
            {example && <ReadingButton lesson={example} />}
          </Details>
        </Modal>
      )}
      {popup === 'log' && (
        <MatchLog key={b.branch} snap={snap} replay={review?.playback} close={() => open('')} />
      )}
      {popup === 'abandon' && b.heist && match.navigation?.afterAbandon &&
        <AbandonHeist match={b} close={() => open('')} complete={match.navigation.afterAbandon} />}
      {popup === 'exit' && (
        <Modal close={() => open('')}>
          <h2>{b.heist ? 'End this heist?' : 'Concede this match?'}</h2>
          <p>This records a loss{b.heist && ' and ends the whole heist'}.
            {b.heist && b.heist.loot.length > 0 && (b.heist.sites?.some(s => s.trial === s.loot)
              ? ' Trials expire at debrief. You can still keep one new kit if you took site loot.'
              : ' If you found new signatures, you can still keep one.')}
            {b.heist && snap.botError ? ' Your replay will be saved.' : ' Use the back arrow to leave and resume later.'}
          </p>
          <button onClick={() => pressed('concede')}>{b.heist ? 'Concede heist' : 'Concede match'}</button>
        </Modal>
      )}
      {popup === 'timing' && <TimingDialog match={match} controls={controls} />}
      {popup === 'mission' && b.heist && <Modal close={() => open('')} label="Heist objective">
        <HeistObjective heist={b.heist} view={v} />
        <button className="primary" onClick={() => open('')}>Return to table</button>
      </Modal>}
      {popup === 'mission' && (v.mission || (b.fullGame && chapter)) && (
        <Modal close={() => open('')}>
          <small className="chapter-label">
            {lesson ? 'Lesson goal' : 'Chapter ' + two(b.chapter!) + ' · ' + (chapter?.title ?? b.title)}
          </small>
          {chapter && b.runId !== 'lessons' ? (
            <MissionStory chapter={chapter} />
          ) : (
            <h2>{lesson?.name ?? 'The Last Address'}</h2>
          )}
          <Orders chapter={v.mission ? { mission: v.mission.id } : chapter!} points={v[b.side].goal} lesson={!!lesson} />
          {chapter && <p><b>Chapter deck</b> · <LessonText>{chapter.strategy}</LessonText></p>}
          {!chapter && !lesson && <p>This saved match from the previous campaign is available in free play.</p>}
          {!!v.mission?.targets.length && <p>A gold diamond on a server shows where to work on this goal.</p>}
          {chapter && b.runId !== 'lessons' && (
            <details className="match-recap">
              <summary>Story so far</summary>
              <p>{chapter.recap}</p>
            </details>
          )}
          <button className="primary" onClick={() => open('')}>
            Return to table
          </button>
        </Modal>
      )}
      {(popup === 'match' || popup === 'menu') && <SettingsDialog match={match} controls={controls} keyboard={keyboard} />}
    </>
  )
}
