import { room, tap, type Tap } from './acoustics.ts'
import { matchSound, type MatchSound } from './match.ts'
import type { MultiplayerAlert } from './alerts.ts'

// Each cue occupies a single mixer channel. Its layers share a clock so a
// fast repeat can fade the entire gesture, including notes yet to sound.
export type Cue =
  | 'select' | 'draw' | 'return' | 'install' | 'play' | 'discard' | 'trash' | 'remove' | 'shuffle'
  | 'access' | 'run' | 'success' | 'jack' | 'stop' | 'rez' | 'derez' | 'iceSwap' | 'break' | 'fire' | 'damage' | 'prevent'
  | 'score' | 'steal' | 'credit' | 'spend' | 'advance' | 'counter' | 'tag' | 'clear'
  | 'mark' | 'purge' | 'turn' | 'win' | 'loss' | 'rewind' | 'request'
  | 'traceHit' | 'traceEvade'

export type BreakSound = { impactMs: number; boosted: boolean }
type Voice = { cue: Cue | MultiplayerAlert | 'match'; start: number; end: number; mute: (at: number) => void }

const reflections: Partial<Record<Voice['cue'], number>> = {
  score: .45, steal: .45, win: .46, loss: .46, match: .49, success: .43,
  fire: .25, run: .35, rez: .29, damage: .26, stop: .31,
}

export function createEffects(ctx: BaseAudioContext, out: AudioNode, onQuiet: () => void, harmony: () => number) {
  const voices = new Set<Voice>()
  let lastCredit = -Infinity
  // Sweep a narrow band of this noise for paper, relays and static. Read
  // from a different spot on each strike so a handful of cards sounds dealt.
  const grain = ctx.createBuffer(1, ctx.sampleRate, ctx.sampleRate)
  const samples = grain.getChannelData(0)
  for (let i = 0; i < samples.length; i++) samples[i] = Math.random() * 2 - 1
  const warm = ctx.createPeriodicWave([0, 0, 0, 0, 0, 0], [0, 1, .26, .08, .036, .018])
  const metal = ctx.createPeriodicWave(new Float32Array(8), [0, 1, .103, -.012, .033, -.062, .023, .013])
  const saw = ctx.createPeriodicWave(new Float32Array(13), [0, 1, .81, -.61, -.33, .44, .23, -.42, -.22, .09, .24, .14, .061])

  function play(sound: Cue | MatchSound | BreakSound | MultiplayerAlert, count = 1, delay = 0, decisive = false) {
    const cue = typeof sound === 'string' ? sound : 'impactMs' in sound ? 'break' : 'match'
    const start = ctx.currentTime + delay
    // Count queued notes too. A second board update can arrive before the
    // delayed response to the first one. Let actions displace UI taps.
    const live = [...voices].filter(v => v.end > start)
    const repeat = live.find(v => v.cue === cue)
    if (repeat && cue !== 'match' && Math.abs(start - repeat.start) < .055) return
    if (repeat) repeat.mute(start)
    else if (live.length >= 4) {
      if (cue === 'select') return
      const oldest = live.find(v => v.cue === 'select') ?? live[0]
      oldest.mute(start)
    }

    const channel = ctx.createGain()
    channel.connect(out)
    const space = reflections[cue]
    const input = space ? ctx.createGain() : channel
    if (space) input.connect(channel)
    const sources = new Map<AudioScheduledSourceNode, number>()
    const voice: Voice = {
      cue, start, end: start,
      mute(at) {
        if (at >= voice.end) return
        const end = at + .016
        channel.gain.cancelScheduledValues(at)
        channel.gain.setValueAtTime(1, at)
        channel.gain.linearRampToValueAtTime(0, end)
        for (const [source, naturalEnd] of sources) if (naturalEnd > end) source.stop(end)
        voice.end = at
      },
    }
    voices.add(voice)
    let last: AudioScheduledSourceNode | undefined

    function envelope(
      source: AudioScheduledSourceNode, signal: AudioNode,
      at: number, peak: number, length: number, attack: number, pan: number, hold = 0,
    ) {
      const gain = ctx.createGain()
      const end = at + length
      gain.gain.value = 0
      gain.gain.setValueAtTime(0, at)
      gain.gain.linearRampToValueAtTime(peak, at + attack)
      if (hold > attack) gain.gain.setValueAtTime(peak, at + hold)
      gain.gain.exponentialRampToValueAtTime(peak * .004, end - .006)
      gain.gain.linearRampToValueAtTime(0, end)
      signal.connect(gain)
      if (pan) {
        const stereo = ctx.createStereoPanner()
        stereo.pan.value = pan
        gain.connect(stereo).connect(input)
      } else gain.connect(input)
      source.stop(end)
      sources.set(source, end)
      if (end > voice.end) {
        last = source
        voice.end = end
      }
    }

    function tone(t: number, hz: number, peak: number, length: number, to = hz, attack = .006, pan = 0, shape = warm) {
      const at = start + t
      const source = ctx.createOscillator()
      source.setPeriodicWave(shape)
      source.frequency.setValueAtTime(hz, at)
      if (to !== hz) source.frequency.exponentialRampToValueAtTime(to, at + length * .65)
      source.start(at)
      envelope(source, source, at, peak, length, attack, pan)
    }

    function noise(t: number, hz: number, peak: number, length: number, to = hz, attack = .004, pan = 0) {
      const at = start + t
      const source = ctx.createBufferSource()
      source.buffer = grain
      const filter = ctx.createBiquadFilter()
      filter.type = 'bandpass'
      filter.Q.value = 1.7
      filter.frequency.setValueAtTime(hz, at)
      if (to !== hz) filter.frequency.exponentialRampToValueAtTime(to, at + length * .75)
      source.connect(filter)
      source.start(at, Math.random() * (1 - length))
      envelope(source, filter, at, peak, length, attack, pan)
    }

    function touch(hit: Tap, t: number, peak: number, speed = 1, pan = 0) {
      const rate = speed * (.955 + .09 * Math.random())
      const source = tap(ctx, hit, rate)
      const at = start + t
      const length = source.buffer!.duration / rate
      source.start(at)
      envelope(source, source, at, peak, length, .001, pan, length * .74)
    }
    // A slightly sharp upper partial keeps a struck note ringing after its attack.
    function glass(t: number, hz: number, peak: number, length: number, pan = 0) {
      tone(t, hz, peak * .88, length, hz, .006, pan, metal)
      tone(t, hz * 3.91, peak * .21, length * .31, hz * 3.91, .003, pan, metal)
      if (length >= .45) tone(t + .013, hz * 2.01, peak * .22, length * .86, hz * 2.006, .019, -pan)
    }
    function latch(t: number, peak = .22) {
      touch('key', t, peak * 2.33, .91)
      tone(t + .024, 227, peak * .49, .15, 160, .002)
    }
    const root = decisive ? 220 : harmony()
    // Bound the length of a large batch. The rhythm distinguishes
    // a single activation from several without counting out every card.
    const beats = Math.max(1, Math.min(4, count))
    function crack(impact = 0, boosted = false) {
      if (boosted && impact >= .08) {
        if (impact >= .18) touch('key', Math.max(0, impact - .48), .112, 1.12)
        const slide = Math.min(.18, impact * .8)
        // Leave a short gap between the slide and the flash.
        noise(impact - slide, 880, .074, slide * .91, 2310, slide * .68)
      }
      // Sound the low hit once. Only the glass tones take this gain.
      const glassLevel = .75
      const spacing = .076
      tone(impact + .003, 147, .138, .289, 80, .007)
      for (let i = 0; i < beats; i++) {
        const t = impact + spacing * i
        const level = i ? .65 - i * .067 : 1
        noise(t, 4800, .203 * level, .152, 2160, .003)
        tone(t, 590, .058 * level, .067, 215, .002, 0, saw)
        tone(t + .004, 2721, .044 * glassLevel * level, .091, 2682, .002, 0, metal)
      }
      tone(impact + .011, 1407, .061 * glassLevel, .14, 1407, .002, .28, metal)
      // One short splinter after the last crack, even for a batch.
      const lastCrack = impact + spacing * (beats - 1)
      const shards = [[.009, 3899], [.023, 1816], [.031, 3260], [.052, 2721], [.073, 2253]] as const
      for (const [i, [lag, hz]] of shards.entries()) {
        const level = (.057 - .008 * i) * glassLevel
        tone(lastCrack + lag, hz, level, .115 - .01 * i, hz * .96, .002, i % 2 ? -.45 : .45, metal)
      }
    }
    if (typeof sound !== 'string') {
      if ('impactMs' in sound) crack(sound.impactMs / 1000, sound.boosted)
      else matchSound(sound, { tone, noise, glass, touch }, root)
    } else switch (sound) {
      case 'select':
        touch('deck', 0, .081, 2.1)
        noise(.007, 2750, .026, .028)
        break
      case 'draw':
        for (let i = 0; i < beats; i++) {
          const t = i * (.084 - .006 * i)
          const pan = (2 * i - beats + 1) * .13
          noise(t, 1480, .157, .207, 3960, .041, pan)
          touch('card', t + .043, .42, .82 + i * .07, pan)
          touch('deck', t + .083, .162, 1.41, pan)
        }
        break
      case 'return':
        touch('deck', 0, .22, 1.22)
        noise(.018, 830, .12, .26, 3250, .064)
        touch('card', .129, .34, 1.17)
        break
      case 'install':
        touch('card', 0, .31, .91)
        noise(.014, 1920, .205, .32, 480, .118)
        touch('key', .103, .416, .88)
        touch('deck', .151, .33, .83)
        tone(.137, 98, .13, .44, 76, .019)
        break
      case 'iceSwap':
        noise(0, 640, .18, .34, 2650, .105, -.35)
        noise(.06, 2650, .18, .34, 640, .105, .35)
        latch(.32, .14)
        break
      case 'play':
        touch('card', 0, .35, 1.1)
        noise(.024, 1010, .13, .23, 2230, .07)
        touch('deck', .108, .32, 1.26)
        glass(.118, root * 1.5, .105, .43)
        break
      case 'discard':
        touch('card', 0, .29, 1.02)
        noise(.003, 3100, .115, .19, 977, .049)
        touch('snap', .113, .32, .96)
        break
      case 'shuffle':
        for (let i = 0; i < 9; i++) {
          const t = .036 * i - .001 * i * i + .018 * Math.random()
          touch('card', t, .126 + .123 * Math.random(), .61 + .79 * Math.random(), .094 * (i - 4))
        }
        touch('deck', .313, .318, 1.31)
        touch('deck', .407, .17, 1.14)
        break
      case 'trash':
        touch('snap', 0, .37, .79)
        noise(.019, 2310, .21, .39, 460)
        for (const t of [.036, .069, .088, .133, .196]) touch('card', t, .31 - t, 1.32 - t * 3)
        touch('deck', .18, .25, .9)
        break
      case 'remove':
        touch('card', 0, .46, .72)
        noise(.044, 840, .16, .57, 4700, .21)
        for (let i = 0; i < 4; i++)
          tone(.107 + i * .066, 110 * 2 ** i, .14 - .023 * i, .21, 110 * 2 ** i, .02, (i - 1) * .26, metal)
        break
      case 'run':
        // Seven accelerating pulses cross the field and end three octaves up.
        touch('key', 0, .37, 1.18)
        tone(.019, 104, .186, .882, 72, .261)
        noise(.012, 388, .15, .57, 3630, .257)
        for (const [i, overtone] of [1, 1.5, 2, 3, 4, 6, 8].entries()) {
          tone(.105 * i - .0058 * i * i, root * overtone, .092 - i * .008, .329, root * overtone, .007, (i - 3) * .21, metal)
        }
        break
      case 'success':
        tone(0, root, .141, .85, root, .023)
        glass(.012, root * 1.5, .134, .7, -.29)
        glass(.084, root * 3, .092, .53, .33)
        glass(.138, root * 4, .096, 1.19, -.19)
        break
      case 'access':
        // The scan answers the success phrase an octave above its fifth.
        touch('card', 0, .248, 1.12)
        noise(0, 1270, .075, .235, 3710, .061)
        tone(.112, root * 6, .055, .084, root * 6, .003)
        tone(.167, root * 6, .047, .09, root * 6, .003)
        tone(.235, root * 3, .092, .213, root * 3, .005)
        break
      case 'jack':
        touch('key', 0, .34, 1.25)
        noise(.022, 3030, .126, .34, 470, .081)
        tone(0, root * 2, .081, .27, root * 2, .009, 0, metal)
        tone(.098, root, .123, .32, root, .016)
        touch('deck', .18, .21, 1.16)
        break
      case 'stop':
        latch(0, .128)
        noise(.022, 1090, .169, .18, 2470, .11)
        touch('snap', .14, .38, .52)
        touch('deck', .146, .36, .54)
        tone(.152, 119, .171, .56, 74, .022)
        tone(.166, 539, .091, .4, 539, .012, 0, metal)
        tone(.181, 1071, .045, .34)
        break
      case 'rez':
        tone(0, 83, .103, .27, 132, .199, 0, saw)
        noise(.02, 490, .14, .36, 2410, .142)
        touch('key', 0, .392, 1.32, -.32)
        touch('key', .088, .383, 1.13, .32)
        touch('snap', .181, .42, .62)
        tone(.192, 91, .191, .83, 64, .02)
        tone(.218, 344, .082, .69, 327, .011, 0, metal)
        tone(.224, 487, .067, .59, 493, .012, 0, metal)
        break
      case 'derez':
        touch('snap', 0, .34, .84)
        tone(.024, 328, .113, .41, 141, .072, 0, saw)
        noise(.04, 2650, .18, .41, 322, .087)
        touch('key', .189, .364, .93)
        break
      case 'break':
        crack()
        break
      case 'fire':
        tone(0, 884, .092, .172, 219, .004, 0, saw)
        noise(.01, 3020, .179, .28, 530)
        touch('snap', .049, .342, .59)
        tone(.06, 138, .19, .51, 93)
        tone(.067, 291, .104, .39, 226, .013, 0, saw)
        break
      case 'prevent':
        touch('key', 0, .34, .85)
        glass(.04, root * 3, .1, .51, -.23)
        glass(.09, root * 4, .092, .47, .23)
        break
      case 'damage':
        // One hit with a ragged tear as cards leave the grip.
        tone(0, 131, .194, .67, 65)
        touch('deck', 0, .31, .67)
        touch('card', .092, .32, .74)
        noise(0, 1100, .38, .49, 190)
        tone(.037, 441, .146, .31, 305, .005, -.32, saw)
        tone(.049, 484, .118, .34, 270, .008, .32, saw)
        for (const t of [.068, .113, .194]) noise(t, 2310, .26, .17, 428)
        break
      case 'score':
        // Same open fifth as a steal, starting an octave lower with a clasp.
        latch(0, .17)
        touch('deck', .079, .294, .92)
        tone(.082, root * .5, .178, 1.24, root * .5, .076)
        glass(.097, root, .137, .86, -.39)
        glass(.216, root * 1.5, .137, .88, .37)
        glass(.379, root * 2, .151, 1.56, -.19)
        tone(.397, root * 4, .053, 1.29, root * 4.01, .073, .25, metal)
        break
      case 'steal':
        touch('card', .012, .31, 1.16)
        noise(.033, 610, .187, .41, 4560, .102)
        tone(.11, root, .188, .93, root, .028)
        glass(.065, root * 3, .087, .41, .46)
        glass(.158, root * 2, .134, .82, -.31)
        glass(.266, root * 3, .097, 1.18, .19)
        glass(.40, root * 4, .092, 1.34, -.26)
        break
      case 'credit':
      case 'spend': {
        // A live audio clock can sleep between effects when music is off.
        // Keep the tap on every credit. Let the ring recover between bursts.
        const when = ctx instanceof AudioContext ? performance.now() / 1000 + delay : start
        const recovery = Math.min(1, Math.max(0, (when - lastCredit - .23) / .63))
        const ringLevel = .46 + .54 * recovery
        lastCredit = when
        const gain = cue === 'credit'
        const strike = Math.random()
        const gap = .046 + strike * .038
        const knock = gain ? 0 : gap
        const ring = gain ? gap : 0
        touch('key', knock, .268, gain ? 1.44 : 1.15)
        touch('deck', knock + .008, gain ? .115 : .238, 1.58)
        const hz = 1344 - 29 * strike
        const length = gain ? .13 + (.36 - .16 * strike) * ringLevel : .15
        tone(ring, hz, .055 * ringLevel, length, hz, .002, 0, metal)
        tone(ring, hz * 2.39, .029 * ringLevel ** 1.35, .204, hz * 2.39, .003, -.24, metal)
        tone(ring + .009, hz * .991, .025 * ringLevel, .23, hz * .986, .003, .22, metal)
        break
      }
      case 'advance':
        for (let i = 0; i < beats; i++) {
          const t = .087 * i
          touch('key', t, .32, 1 + i * .09)
          touch('deck', t + .015, .23, 1.21)
          glass(t + .031, root * [2, 2.25, 8 / 3, 3][i], .092, .44)
        }
        break
      case 'counter':
        latch(0, .12)
        tone(.022, 392, .075, .31)
        break
      case 'tag':
        // Two short pulses and a longer one as the pitches lock together.
        for (const t of [0, .09, .205]) {
          const length = t === .205 ? .43 : .16
          tone(t, 660, .128, length, 660, .008)
          tone(t, 698, .089, length, 654, .013)
        }
        break
      case 'clear':
        glass(0, 330, .16, .34)
        tone(.086, 494, .116, .44)
        break
      case 'mark':
        glass(0, 588, .134, .28)
        glass(.12, 588, .131, .46)
        tone(.12, 147, .136, .39)
        break
      case 'traceHit':
        tone(0, 660, .12, .23, 330)
        latch(.19, .18)
        tone(.19, 165, .135, .31)
        break
      case 'traceEvade':
        tone(0, 330, .12, .25, 660)
        glass(.16, 990, .09, .42, .3)
        break
      case 'purge':
        noise(0, 330, .28, .63, 2400, .16)
        tone(.064, 132, .19, .66, 55)
        noise(.24, 2300, .28, .36, 200)
        break
      case 'turn':
        glass(0, root, .115, .42, -.35)
        tone(.104, root * 1.5, .139, .764, root * 1.5, .061, .32)
        tone(.128, root * 3, .064, .727, root * 3.01, .082, .15, metal)
        break
      case 'win':
        tone(0, 110, .21, 2, 110, .045)
        glass(.04, 330, .16, 1.24, -.32)
        glass(.21, 494, .142, 1.13, .32)
        glass(.42, 587, .12, .8, -.32)
        glass(.69, 660, .161, 1.82, .32)
        tone(.6, 440, .115, 1.7, 440, .21, -.24)
        break
      case 'loss':
        tone(0, 110, .206, 2.4, 110, .102)
        tone(0, 330, .145, 1.4, 330, .038, -.34)
        glass(.26, 262, .137, 1.44, .29)
        tone(.66, 220, .158, 1.74, 220, .098)
        break
      case 'rewind':
        noise(0, 1650, .26, .32, 425, .186)
        tone(0, 660, .126, .28, 220, .181)
        glass(.218, 220, .18, .49)
        break
      case 'request':
        glass(0, 440, .158, .37)
        glass(.199, 587, .141, .51)
        break
      // A low welcome, a rising triad and a short descending reply share
      // the same timbre but stay distinct away from the screen.
      case 'join':
        glass(0, 330, .17, .46)
        glass(.14, 494, .18, .62)
        break
      case 'ready':
        glass(0, 440, .16, .34)
        glass(.105, 554, .16, .38)
        glass(.21, 660, .19, .71)
        break
      case 'chat':
        glass(0, 880, .126, .18)
        glass(.084, 660, .143, .34)
        break
      default:
        sound satisfies never
    }
    if (space) {
      // The room belongs to this channel. Skip and rapid repeats fade
      // the reflections together with the dry sound.
      const verb = room(ctx, 'effect')
      const wet = ctx.createGain()
      input.connect(verb).connect(wet).connect(channel)
      wet.gain.value = space
      wet.gain.setValueAtTime(space, start + (voice.end - start) * .71)
      wet.gain.linearRampToValueAtTime(0, voice.end)
    }
    if (last) last.onended = () => {
      if (space) input.disconnect()
      channel.disconnect()
      voices.delete(voice)
      if (!voices.size) onQuiet()
    }
    return () => voice.mute(ctx.currentTime)
  }

  function stop(keepAlerts = false) {
    for (const v of voices) {
      if (keepAlerts && (v.cue === 'join' || v.cue === 'ready' || v.cue === 'chat')) continue
      v.mute(ctx.currentTime)
    }
  }
  return { play, stop, get active() { return voices.size > 0 } }
}
