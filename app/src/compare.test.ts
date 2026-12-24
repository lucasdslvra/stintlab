import { expect, test } from 'vitest'
import type { Analysis } from './api'
import { cornerGains, doubts, gain, summary } from './compare'

const stint = (times: number[], corner: number, extra: Partial<Analysis> = {}) =>
  ({
    laps: times.map((time_ms) => ({ time_ms, speed: [100, 250] })),
    corners: [{ passes: times.map(() => ({ time_ms: corner })) }],
    fuel_start: 40,
    ...{ air_temp: 22, road_temp: 30, grip: 0.98, wind: 5 },
    ...extra,
  }) as unknown as Analysis

test('mesure un gain net', () => {
  const [before, after] = [stint([90_100, 90_000, 90_050], 5_000), stint([89_700, 89_720, 89_650], 4_800)]
  const { ms, clear } = gain(before, after)
  expect([Math.round(ms), clear]).toEqual([360, true])
  expect(cornerGains(before, after)).toEqual([200])
  expect(summary(before)).toEqual({ best: 90_000, mean: 90_050, spread: 100, top: 250 })
  expect(doubts(before, after, 1)).toEqual([])
})

test('ne conclut pas quand les tours varient trop', () => {
  expect(gain(stint([90_000, 91_500], 1), stint([89_900, 91_200], 1)).clear).toBe(false)
  expect(gain(stint([90_000], 1), stint([89_000], 1)).clear).toBe(false)
})

test('signale ce qui fausse la comparaison', () => {
  const before = stint([1, 1], 1)
  expect(doubts(before, stint([1, 1, 1], 1, { road_temp: 36, fuel_start: 20 }), 4)).toHaveLength(4)
  expect(doubts(stint([1, 1, 1], 1), stint([1, 1, 1], 1, { road_temp: 34, grip: 0 }), 1)).toHaveLength(2)
  expect(doubts(stint([1, 1, 1], 1), stint([1, 1, 1], 1), null)).toEqual(['Le setup d’un des stints est inconnu.'])
})
