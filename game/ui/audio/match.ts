export type MatchSound = {
  style: 'handshake' | 'crosscut'
  beat: 'opening' | 'win' | 'loss'
  durationMs: number
}

type Strike = (at: number, hz: number, peak: number, length: number, to?: number, attack?: number, pan?: number) => void
type Instruments = {
  tone: Strike
  noise: Strike
  glass: (at: number, hz: number, peak: number, length: number, pan?: number) => void
}

// Anchors follow the visual timeline, while strikes retain their natural
// pitch and attack. The fifth (A/E) connects to the score's suspended coda.
export function matchSound({ style, beat, durationMs }: MatchSound, { tone, noise, glass }: Instruments) {
  const length = durationMs / 1000
  const cut = style === 'crosscut'
  const win = beat === 'win'

  // Reduced motion lands directly on the next choice. It still needs a
  // distinct sound, with no delayed sweep or slow fade over the new screen.
  if (length <= 0) {
    if (beat === 'opening') {
      noise(0, 1400, .17, .11, 3200)
      tone(.025, 330, .105, .15)
    } else {
      glass(0, win ? 440 : 330, .116, .15)
      tone(.056, win ? 660 : 220, .13, .16)
    }
    return
  }

  if (beat === 'opening') {
    if (cut) {
      // The two sides meet at the seam. A soft opening fifth hangs under
      // the portraits, then two opposing washes part with the panels.
      tone(0, 110, .164, length * .62, 110, .056)
      tone(.045, 165, .089, length * .58, 165, .08, -.19)
      glass(.105 * length, 440, .105, .47, .22)
      const split = length * .42
      noise(split, 580, .2, .35, 2450, .088, -.58)
      noise(split + .035, 940, .18, .32, 3150, .085, .58)
      tone(split, 165, .137, .31, 92, .04)
    } else {
      // Two short pings leave the identity rails, then lock together on
      // the first target. Keep the repeating raid intro small and dry.
      glass(.034 * length, 494, .104, .21, -.42)
      glass(.143 * length, 660, .109, .22, .42)
      tone(.4 * length, 247, .125, .17, 165, .004)
      noise(.4 * length, 2180, .115, .075, 720)
    }

    // Three light paper strokes cover the five cards fanning into place.
    // They run on the same mixer channel as the intro so skip cancels all.
    const start = cut ? .595 : .32
    for (let i = 0; i < 3; i++) {
      const at = length * (start + .083 * i)
      noise(at, 1060 + i * 140, .17, .119, 3250, .028, (i - 1) * .35)
      tone(at + .03, 248, .065, .087, 143, .003, (i - 1) * .24)
    }
    return
  }

  // Keep the first third clear for the decisive damage, steal or score
  // cue. Resolve as the result lands. Defeat falls one fifth, without a
  // harsh buzzer interrupting the campaign's spoken reaction.
  const reveal = .37 * length
  const a = win ? 330 : 494
  const b = win ? 494 : 330
  if (cut) {
    noise(reveal - .073, 750, .128, .27, win ? 2250 : 340, .072)
    tone(reveal, 110, .145, .56 * length, 110, .042)
    glass(reveal, a, .11, .36 * length, -.29)
    glass(reveal + .112 * length, b, .114, .4 * length, .26)
    tone(reveal + .235 * length, win ? 660 : 220, .098, .365 * length, win ? 660 : 220, .048)
  } else {
    noise(reveal, 1480, .111, .095, 600)
    tone(reveal, 158, .127, .25, 110, .014)
    glass(reveal + .024, a, .122, .26, -.23)
    glass(reveal + .13, b, .117, .36, .23)
  }
}
