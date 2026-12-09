// The pinned OTel JS explicit histogram creates the attribute stream before
// ignoring NaN in its accumulator. This leaves count, sum and every bucket at
// zero, with no min/max. record(0) would invent an observation. The OTLP
// export test checks this SDK behavior on upgrades.
export function seedHistogram(histogram: { record(value: number, attributes: Record<string, string>): void },
  attributes: Record<string, string> = {}) {
  histogram.record(NaN, attributes)
}
