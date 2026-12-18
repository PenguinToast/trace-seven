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

export function createEffects(ctx: BaseAudioContext, out: AudioNode, onQuiet: () => void) {
  const voices = new Set<Voice>()
  // Sweep a narrow band of this noise for paper, relays and static. Read
  // from a different spot on each strike so a handful of cards sounds dealt.
  const grain = ctx.createBuffer(1, ctx.sampleRate, ctx.sampleRate)
  const samples = grain.getChannelData(0)
  for (let i = 0; i < samples.length; i++) samples[i] = Math.random() * 2 - 1
  const warm = ctx.createPeriodicWave([0, 0, 0, 0, 0, 0], [0, 1, .26, .08, .036, .018])

  function play(sound: Cue | MatchSound | BreakSound | MultiplayerAlert, count = 1, delay = 0) {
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
      at: number, peak: number, length: number, attack: number, pan: number,
    ) {
      const gain = ctx.createGain()
      const end = at + length
      gain.gain.setValueAtTime(0, at)
      gain.gain.linearRampToValueAtTime(peak, at + attack)
      gain.gain.exponentialRampToValueAtTime(peak * .004, end - .006)
      gain.gain.linearRampToValueAtTime(0, end)
      signal.connect(gain)
      if (pan) {
        const stereo = ctx.createStereoPanner()
        stereo.pan.value = pan
        gain.connect(stereo).connect(channel)
      } else gain.connect(channel)
      source.stop(end)
      sources.set(source, end)
      if (end > voice.end) {
        last = source
        voice.end = end
      }
    }

    function tone(t: number, hz: number, peak: number, length: number, to = hz, attack = .006, pan = 0) {
      const at = start + t
      const source = ctx.createOscillator()
      source.setPeriodicWave(warm)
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

    // The inharmonic upper partial dies away quickly, leaving the pitch.
    function glass(t: number, hz: number, peak: number, length: number, pan = 0) {
      tone(t, hz, peak, length, hz, .005, pan)
      tone(t, hz * 2.72, peak * .19, length * .36, hz * 2.7, .003, pan)
    }
    function latch(t: number, peak = .22) {
      tone(t, 280, peak, .14, 115, .003)
      noise(t, 2500, peak, .06, 750)
    }
    // Keep a large batch under a quarter second. The rhythm distinguishes
    // a single activation from several without counting out every card.
    const beats = Math.max(1, Math.min(4, count))
    function crack(impact = 0, boosted = false) {
      // Charge while the breaker gains strength. Only the lead-in changes
      // with playback speed. The cracks keep their attack and natural pitch.
      if (boosted && impact >= .08) {
        tone(0, 165, .077, impact, 330, impact * .82)
        const sweep = Math.min(.38, impact)
        noise(impact - sweep, 660, .14, sweep, 2750, sweep * .77)
      }
      for (let i = 0; i < beats; i++) {
        const t = impact + i * .063
        noise(t, 2870, .35, .12, 1120)
        tone(t, 590, .145, .097, 190, .002)
      }
      glass(impact + beats * .063 - .04, 880, .086, .34, -.42)
      glass(impact + beats * .063, 1420, .057, .22, .43)
    }
    if (typeof sound !== 'string') {
      if ('impactMs' in sound) crack(sound.impactMs / 1000, sound.boosted)
      else matchSound(sound, { tone, noise, glass })
    } else switch (sound) {
      case 'select':
        tone(0, 470, .07, .065, 360, .003)
        noise(0, 1800, .055, .034)
        break
      case 'draw':
        for (let i = 0; i < beats; i++) {
          const t = i * .077
          noise(t, 1050, .34, .19, 4100, .056)
          tone(t + .06, 330, .12, .085, 165, .002)
        }
        break
      case 'return':
        latch(0, .1)
        noise(.025, 680, .26, .25, 3100, .08)
        tone(.032, 165, .08, .17, 330, .018)
        break
      case 'install':
        noise(0, 1250, .32, .25, 370, .105)
        latch(.126)
        tone(.14, 110, .15, .32)
        break
      case 'iceSwap':
        noise(0, 640, .18, .34, 2650, .105, -.35)
        noise(.06, 2650, .18, .34, 640, .105, .35)
        latch(.32, .14)
        break
      case 'play':
        noise(0, 930, .27, .23, 2500, .073)
        latch(.09, .14)
        glass(.092, 330, .15, .38)
        break
      case 'discard':
        noise(0, 2800, .28, .23, 780, .06)
        latch(.108, .13)
        break
      case 'shuffle':
        for (let i = 0; i < 6; i++) noise(.027 * i, 1580 + 290 * i, .22, .077, 930)
        latch(.22, .15)
        break
      case 'trash':
        latch(0, .16)
        noise(0, 1540, .39, .33, 300)
        for (const t of [.036, .062, .11, .18]) noise(t, 3400, .21, .07, 800)
        break
      case 'remove':
        noise(0, 400, .23, .48, 2400, .23)
        tone(0, 660, .19, .35, 110, .22)
        glass(.26, 990, .085, .48)
        break
      case 'run':
        tone(0, 83, .24, .57, 165, .16)
        noise(0, 330, .33, .46, 2800, .18)
        for (let i = 0; i < 4; i++) tone(.08 * i, 165 * (i + 1), .11, .33, 165 * (i + 1), .009, i * .35 - .52)
        break
      case 'success':
        tone(0, 220, .22, .72)
        glass(.04, 494, .16, .54, -.4)
        glass(.132, 660, .17, .78, .4)
        break
      case 'jack':
        noise(0, 2610, .25, .26, 310, .057)
        tone(0, 440, .167, .275, 165, .038)
        latch(.16, .12)
        break
      case 'stop':
        // A bolt slides, then slams shut. The short metallic ring
        // carries the second impact on speakers that lose the low thud.
        latch(0, .14)
        noise(.012, 1440, .27, .14, 2340, .088)
        tone(.103, 119, .18, .54, 74, .022)
        tone(.105, 231, .135, .34)
        tone(.117, 440, .094, .29)
        tone(.109, 1071, .07, .22)
        noise(.107, 2890, .15, .105, 530)
        break
      case 'access':
        // A swipe, two scan pulses and a lower reply. Leave room for
        // the rising chime when success and access arrive together.
        noise(0, 920, .12, .22, 3000, .065)
        tone(.09, 1174, .081, .08)
        tone(.14, 1174, .068, .07)
        tone(.21, 880, .104, .18)
        break
      case 'rez':
        noise(0, 360, .3, .27, 2160, .11)
        tone(0, 110, .18, .32, 330, .12)
        latch(.156)
        tone(.174, 165, .17, .56)
        break
      case 'derez':
        latch(0, .14)
        tone(.03, 330, .16, .39, 110, .04)
        noise(.04, 1800, .24, .34, 310, .07)
        break
      case 'break':
        crack()
        break
      case 'fire':
        tone(0, 620, .182, .316, 98)
        noise(0, 2630, .224, .27, 280)
        tone(.089, 147, .14, .33)
        break
      case 'prevent':
        tone(0, 245, .13, .15, 370)
        glass(.04, 740, .1, .31, -.23)
        glass(.09, 1110, .07, .35, .23)
        break
      case 'damage':
        // One hit with a ragged tear as cards leave the grip.
        tone(0, 131, .22, .67, 65)
        noise(0, 1100, .38, .49, 190)
        tone(.037, 441, .122, .31, 305)
        tone(.049, 484, .094, .34, 270)
        for (const t of [.068, .113, .194]) noise(t, 2310, .26, .17, 428)
        break
      case 'score':
      case 'steal': {
        // One agenda motif, sealed with a clasp or snatched with a swipe.
        if (cue === 'score') latch(0)
        else noise(0, 450, .35, .32, 3800, .09)
        const root = cue === 'score' ? 147 : 220
        tone(.084, root, .23, .89)
        glass(.124, root * 2, .148, .77, -.38)
        glass(.229, root * 3, .16, .86, .38)
        glass(.38, root * 4, .105, .88)
        break
      }
      case 'credit':
      case 'spend': {
        // A credit rings free. Spending catches it with a dull knock.
        // Vary the spacing and resonance while keeping the pitches fixed.
        const gain = cue === 'credit'
        const strike = Math.random()
        const gap = .032 + strike * .032
        const knock = gain ? 0 : gap
        const ring = gain ? gap : 0
        noise(knock, 3400, .19, .08, 1100, .002)
        tone(knock, 330, .11, gain ? .12 : .21, gain ? 310 : 220, .003)
        tone(ring, 1320, gain ? .068 : .058, gain ? .28 + .1 * strike : .13, 1320, .003)
        tone(ring, 2130, .042 - .02 * strike, .2, 2080, .002)
        break
      }
      case 'advance':
        for (let i = 0; i < beats; i++) {
          const t = .073 * i
          latch(t, .105)
          tone(t, 147, .125, .2)
          glass(t + .023, [440, 494, 587, 660][i], .1, .31)
        }
        break
      case 'counter':
        latch(0, .09)
        tone(.012, 392, .13, .23)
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
        tone(0, 220, .14, .44, 220, .07, -.35)
        tone(.132, 330, .16, .58, 330, .076, .35)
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
    if (last) last.onended = () => {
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
