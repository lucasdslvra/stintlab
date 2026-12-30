import { expect, test } from 'vitest'
import type { Lap, Live, Stint } from './api'
import { follow, NO_TRACE, PLACES, type SpeedTrace } from './trace'

const stint = (laps: Partial<Lap>[], more: Partial<Stint> = {}) =>
  ({ state: 'running', laps, current_lap: laps.length + 1, best_ms: laps.length ? 100 : null, ...more }) as Stint
const at = (pos: number, speed = 100) => ({ pos, speed }) as Live

function drive(trace: SpeedTrace, current: Stint, speed: number, from = 0) {
  for (let pos = from; pos < 1; pos += 0.01) trace = follow(trace, { live: at(pos, speed), stint: current })
  return trace
}

test('suit la vitesse du tour en cours', () => {
  let trace = follow(NO_TRACE, { live: at(0, 100), stint: stint([]) })
  trace = follow(trace, { live: at(0.01, 140), stint: stint([]) })
  expect(trace.current.slice(0, 6)).toEqual([100, 110, 120, 130, 140, null])
})

test('garde le meilleur tour complet comme référence', () => {
  const best = { number: 1, time_ms: 100, status: 'valid' } as const
  let trace = drive(NO_TRACE, stint([]), 150)
  trace = follow(trace, { live: at(0, 90), stint: stint([best]) })
  expect(trace.best?.lap).toBe(1)
  expect(trace.best?.speeds[PLACES / 2]).toBe(150)
  expect(trace.current[1]).toBeNull()
  // Un tour moins bon ne remplace pas la référence.
  trace = drive(trace, stint([best]), 120)
  trace = follow(trace, { live: at(0), stint: stint([best, { number: 2, time_ms: 110, status: 'valid' }]) })
  expect(trace.best?.lap).toBe(1)
  // Un nouveau stint oublie tout.
  expect(follow(trace, { live: at(0), stint: stint([]) }).best).toBeNull()
})

test('ne prend pas un tour suivi en cours de route pour référence', () => {
  let trace = drive(NO_TRACE, stint([]), 150, 0.4)
  trace = follow(trace, { live: at(0), stint: stint([{ number: 1, time_ms: 100, status: 'valid' }]) })
  expect(trace.best).toBeNull()
})
