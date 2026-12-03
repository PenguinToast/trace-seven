import { cue, type useAudioSettings } from '../audio.ts'
import { Icon } from '../icons.tsx'

export function AudioSettings({ audio }: { audio: ReturnType<typeof useAudioSettings> }) {
  const { muted, mute, buttons, setButtons } = audio
  const levels = [
    ['Music', audio.music, audio.setMusic],
    ['Effects', audio.effects, audio.setEffects],
    ['Campaign voices', audio.voices, audio.setVoices],
  ] as const
  return (
    <section className="audioSettings" aria-label="Audio">
      <div className="row">
        <h3>Audio</h3>
        <button className="bare" onClick={() => mute(!muted)}>
          <Icon name={muted ? 'mute' : 'sound'} />{muted ? 'Unmute all' : 'Mute all'}
        </button>
      </div>
      {levels.map(([name, level, set]) => {
        const value = level ? Math.round(level * 100) + '%' : 'Off'
        return (
          <label key={name}>
            {name}
            <input type="range" min="0" max="1" step=".01" value={level}
              aria-label={name} aria-valuetext={value}
              onChange={e => set(e.currentTarget.valueAsNumber)}
              onPointerUp={() => { if (name === 'Effects') cue('credit') }}
              onKeyUp={e => {
                if (name === 'Effects' && e.key.startsWith('Arrow')) cue('credit')
              }} />
            <span aria-hidden="true">{value}</span>
          </label>
        )
      })}
      <label>
        <input type="checkbox" checked={buttons} onChange={e => setButtons(e.target.checked)} />
        Button sounds
      </label>
      <label>
        <input type="checkbox" checked={audio.alerts} onChange={e => audio.setAlerts(e.target.checked)} />
        Multiplayer alerts in background
      </label>
      <p>{muted ? 'All audio is muted. Your levels are saved.' : 'Music and effects soften during dialogue.'} Campaign voices are AI-generated.</p>
    </section>
  )
}
