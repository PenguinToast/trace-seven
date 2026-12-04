// Public draws only. Neither the match identifier nor these shuffles
// depend on the private seed used for the Corp and its deck.
export function dealSeed(id: string) {
  let seed = 0x811c9dc5
  for (const char of id) seed = Math.imul(seed ^ char.codePointAt(0)!, 0x01000193)
  return seed >>> 0
}

export function shuffler(seed: number) {
  let state = seed | 0 || 1
  return <T>(list: readonly T[]) => {
    const a = [...list]
    for (let i = a.length - 1; i > 0; i--) {
      state ^= state << 13
      state ^= state >>> 17
      state ^= state << 5
      const j = (state >>> 0) % (i + 1)
      const tmp = a[i]
      a[i] = a[j]
      a[j] = tmp
    }
    return a
  }
}
