import { expect, test } from 'vitest'
import type { Corner, Pass } from './api'
import { braking, cause, habits } from './driving'
import { placeAt, timeAt } from './replay'

const best: Pass = { min_speed: 100, time_ms: 5000, loss_ms: 0, brake_m: 80, throttle_m: 10 }
const slow: Pass = { min_speed: 95, time_ms: 5150, loss_ms: 150, brake_m: 100, throttle_m: 25 }
const corner = (passes: Pass[], loss_ms: number, origin?: 'setup' | 'driver') =>
  ({ passes, loss_ms, defect: origin ? { origin } : null }) as unknown as Corner

test('sépare la voiture du pilotage', () => {
  const laps = [best, slow, slow]
  expect(cause(corner(laps, 100))).toBe('driver')
  expect(cause(corner(laps, 100, 'driver'))).toBe('driver')
  expect(cause(corner(laps, 10, 'setup'))).toBe('setup')
  expect(cause(corner(laps, 100, 'setup'))).toBe('both')
  expect(cause(corner(laps, 10))).toBe('none')
  expect(cause(corner([best, slow], 75))).toBe('unknown')
})

test('dit ce que font les passages lents', () => {
  expect(habits(corner([best, slow, slow], 100))).toEqual([
    { type: 'brake_early', metres: 20 },
    { type: 'slow_apex', speed: 5 },
    { type: 'late_throttle', metres: 15 },
  ])
  expect(habits(corner([best, { ...slow, brake_m: 70, min_speed: 100, throttle_m: null }], 75))).toEqual([
    { type: 'brake_late', metres: 10 },
  ])
  expect(habits(corner([best, best], 0))).toEqual([])
})

test('mesure le point de freinage', () => {
  expect(braking(corner([best, slow], 75))).toEqual({ mean: 90, spread: 10, best: 80, gain: 10 })
  expect(braking(corner([best, { ...slow, brake_m: null }], 75))).toBeNull()
})

test('rejoue un tour', () => {
  const lap = { time: [0, 100, 300], time_ms: 400 }
  expect([0, 50, 200, 350, 400, 999].map((ms) => placeAt(lap, ms))).toEqual([0, 0.5, 1.5, 2.5, 3, 3])
  expect([0, 0.5, 1.5, 2.5, 3].map((p) => timeAt(lap, p))).toEqual([0, 50, 200, 350, 400])
})
