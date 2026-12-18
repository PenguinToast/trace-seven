import { useLanguage } from '../i18n/language.tsx'
import { cue, type useAudioSettings } from '../audio.ts'
import { Icon } from '../icons.tsx'
import { Select } from '../Select.tsx'
import { SettingsHelp } from '../SettingsHelp.tsx'

function Volume({ name, level, set, preview }: {
  name: string; level: number; set: (level: number) => void; preview?: () => void
}) {
  const { t } = useLanguage()
  const value = level ? Math.round(level * 100) + '%' : t('Off')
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
  const { t } = useLanguage()
  const { muted, mute, buttons, setButtons } = audio
  return (
    <section className="audioSettings" aria-label={t('Audio')} aria-describedby="audio-note">
      <div className="row">
        <div className="settingName">
          <h3>{t('Audio')}</h3>
          <SettingsHelp id="audio" label={t('Audio')}
            help={t(muted ? 'All audio is muted. Your levels are saved.' : 'Music and effects soften during dialogue.')} />
        </div>
        <button className="bare" onClick={() => mute(!muted)}>
          <Icon name={muted ? 'mute' : 'sound'} />{t(muted ? 'Unmute all' : 'Mute all')}
        </button>
      </div>
      <label>
        {t('Soundtrack')}
        <Select value={audio.soundtrack} onChange={e => audio.setSoundtrack(e.currentTarget.value)}
          aria-describedby={!audio.music ? 'music-off-note' : muted ? 'audio-note' : undefined}>
          <option value="cycle">{t('Cycle all')}</option>
          <option value="theme">Trace Seven</option>
          <option value="transit">{t('Night Transit')}</option>
          <option value="daybreak">{t('Daybreak')}</option>
          <option value="orbit">{t('Low Orbit')}</option>
        </Select>
      </label>
      <Volume name={t('Music')} level={audio.music} set={audio.setMusic} />
      {!audio.music && <p id="music-off-note">{t('Turn up Music to hear the soundtrack.')}</p>}
      <Volume name={t('Effects')} level={audio.effects} set={audio.setEffects} preview={() => cue('credit')} />
      <Volume name={t('Campaign voices')} level={audio.voices} set={audio.setVoices} />
      <label>
        <input type="checkbox" checked={buttons} onChange={e => setButtons(e.target.checked)} />
        {t('Button sounds')}
      </label>
      <label>
        <input type="checkbox" checked={audio.alerts} onChange={e => audio.setAlerts(e.target.checked)} />
        {t('Multiplayer alerts in background')}
      </label>
      <p>{t('Campaign voices are AI-generated.')}</p>
    </section>
  )
}
