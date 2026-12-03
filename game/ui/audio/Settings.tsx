import { cue, type useAudioSettings } from '../audio.ts'
import { Icon } from '../icons.tsx'

function Volume({ name, level, set, preview }: {
  name: string; level: number; set: (level: number) => void; preview?: () => void
}) {
  const value = level ? Math.round(level * 100) + '%' : 'Off'
  return <label>
    {name}
    <input type="range" min="0" max="1" step=".01" value={level}
      aria-label={name} aria-valuetext={value}
      onChange={e => set(e.currentTarget.valueAsNumber)}
      onPointerUp={preview}
      onKeyUp={e => {
        if (e.key.startsWith('Arrow') || ['PageUp', 'PageDown', 'Home', 'End'].includes(e.key)) preview?.()
      }} />
    <span aria-hidden="true">{value}</span>
  </label>
}

export function AudioSettings({ audio }: { audio: ReturnType<typeof useAudioSettings> }) {
  const { muted, mute, buttons, setButtons } = audio
  return (
    <section className="audioSettings" aria-label="Audio">
      <div className="row">
        <h3>Audio</h3>
        <button className="bare" onClick={() => mute(!muted)}>
          <Icon name={muted ? 'mute' : 'sound'} />{muted ? 'Unmute all' : 'Mute all'}
        </button>
      </div>
      <Volume name="Music" level={audio.music} set={audio.setMusic} />
      <Volume name="Effects" level={audio.effects} set={audio.setEffects} preview={() => cue('credit')} />
      <Volume name="Campaign voices" level={audio.voices} set={audio.setVoices} />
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
