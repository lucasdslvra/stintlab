import { expect, test } from 'vitest'
import { coldLeft, netGap, overcut, rejoin, undercut } from './duel'
import { paceOf } from './wear'

const car = (age: number | null, paceMs: number | null = null) => ({ age, paceMs })

test('l’undercut passe quand les pneus neufs valent plus que l’écart', () => {
  // 100 ms par tour, 15 tours de pneus : 1,6 s de mieux au premier tour, moins 0,5 s à froid.
  expect(undercut(car(15), car(15), 500, 100, 500)).toEqual({ can: true, laps: 1, aheadMs: 600 })
  expect(undercut(car(15), car(15), 2_000, 100, 500)).toMatchObject({ can: true, laps: 2 })
  expect(undercut(car(5), car(5), 1_000, 100, 500)).toEqual({ can: false, missMs: 1_400, inLaps: 14 })
})

test('le rythme mesuré compte plus que la supposition', () => {
  // Celui de devant est plus lent d'une demi-seconde.
  expect(undercut(car(5, 90_000), car(5, 90_500), 500, 100, 0)).toMatchObject({ can: true, laps: 1, aheadMs: 600 })
})

test('ne juge pas sans usure ni âge des pneus', () => {
  expect(undercut(car(5), car(null), 500, 100, 500)).toBeNull()
  expect(undercut(car(5), car(5), 500, 0, 500)).toBeNull()
  expect(overcut(car(5), car(null), 500, 100, 500)).toBeNull()
})

test('l’overcut demande des pneus froids lents ou une voiture plus rapide', () => {
  expect(overcut(car(3), car(3), 500, 50, 2_000)).toEqual({ can: true, laps: 1, gainMs: 1_800 })
  expect(overcut(car(20), car(20), 500, 100, 1_000)).toEqual({ can: false, laps: 1, gainMs: -1_100 })
  // Plus rapide que lui même avec ses vieux pneus.
  expect(overcut(car(5, 89_000), car(5, 90_000), 800, 50, 0)).toMatchObject({ can: true, laps: 2 })
})

test('l’overcut ne compte que les pneus froids qui restent à payer', () => {
  expect(coldLeft(0, 0.25, 2_000)).toBe(1_500)
  expect(coldLeft(1, 0.25, 2_000)).toBe(0)
  expect(coldLeft(null, 0.25, 2_000)).toBe(0)
  // Un tour après son arrêt, ses pneus sont chauds : rester en piste ne rapporte plus rien.
  expect(overcut(car(10), car(0), 500, 50, coldLeft(0, 0, 2_000))).toMatchObject({ can: true, laps: 1 })
  expect(overcut(car(11), car(1), 500, 50, coldLeft(1, 0, 2_000))).toMatchObject({ can: false })
})

test('compte les arrêts que l’autre a déjà faits', () => {
  // Derrière moi en piste mais déjà arrêté : il me devance en réalité.
  expect(netGap(-28_000, 1, 0, 30_000)).toBe(2_000)
  expect(netGap(28_000, 0, 1, 30_000)).toBe(-2_000)
  expect(netGap(1_500, 1, 1, 30_000)).toBe(1_500)
})

test('dit où je ressors des stands', () => {
  const cars = [8_000, 2_000, -3_000, -20_000, -45_000].map((gap_ms) => ({ gap_ms }))
  expect(rejoin(cars, 2, 30_000)).toEqual({ place: 5, frontMs: 10_000, behindMs: 15_000 })
  expect(rejoin([], 0, 30_000)).toEqual({ place: 1, frontMs: null, behindMs: null })
})

const stint = (count: number, ms: (i: number) => number) => ({
  fuel_start: 50, fuel_per_lap: 2,
  laps: Array.from({ length: count }, (_, i) => ({ number: i + 3, time_ms: ms(i) })),
})

test('mesure l’usure une fois l’essence retirée', () => {
  // La voiture s'allège de 40 ms par tour et perd 100 ms de pneus.
  const found = paceOf(stint(12, (i) => 90_000 + 60 * i + (i % 2 ? 40 : -40)), 100, 20)!
  expect(found.wearMs).toBeGreaterThan(85)
  expect(found.wearMs).toBeLessThan(115)
  expect(found.lapMs).toBeCloseTo(90_000 - 200, -2)
})

test('ne prend pas du hasard pour de l’usure', () => {
  const noise = [300, -200, 100, -350, 250, 0, -150, 200, 50, -100]
  expect(paceOf(stint(10, (i) => 90_000 + noise[i]!), 100, 20)!.wearMs).toBeNull()
  expect(paceOf(stint(5, (i) => 90_000 + 300 * i), 100, 20)!.wearMs).toBeNull()
  expect(paceOf(stint(0, () => 0), 100, 20)).toBeNull()
})
