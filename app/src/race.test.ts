import { expect, test } from 'vitest'
import { pitStops, strategy, type RacePlan } from './race'

const plan = (p: Partial<RacePlan>) =>
  strategy({ length: { laps: 20 }, lapMs: 90_000, perLap: 2.5, spare: 1, tank: 100, tyreLaps: null, stopSeconds: 30, ...p })

test('course d’une traite', () => {
  expect(plan({})).toEqual({
    laps: 20, fuel: 53, relays: [{ laps: 20, fuel: 53, tyres: false }], limit: null, totalMs: 1_800_000,
  })
})

test('s’arrête quand le réservoir est trop petit', () => {
  const s = plan({ tank: 30 })!
  expect(s.relays).toEqual([
    { laps: 10, fuel: 28, tyres: false },
    { laps: 10, fuel: 25, tyres: false },
  ])
  expect([s.limit, s.totalMs]).toEqual(['fuel', 1_830_000])
  expect(plan({ tank: 4 })).toBeNull()
})

test('change les pneus seulement quand il le faut', () => {
  const s = plan({ tyreLaps: 8 })!
  expect([s.limit, s.relays.map((r) => r.laps), s.relays.map((r) => r.tyres)]).toEqual([
    'tyres', [7, 7, 6], [false, true, true],
  ])
  // Trois relais d'essence, mais un train de pneus en tient deux.
  expect(plan({ tank: 20, tyreLaps: 15 })!.relays.map((r) => r.tyres)).toEqual([false, false, true])
})

test('une course en minutes finit le tour commencé', () => {
  expect(plan({ length: { minutes: 30 } })!.laps).toBe(20)
  expect(plan({ length: { minutes: 31 } })!.laps).toBe(21)
  // Un arrêt prend du temps : deux tours de moins.
  expect(plan({ length: { minutes: 60 }, tank: 60, stopSeconds: 180 })!.laps).toBe(38)
})

test('donne les arrêts à annoncer', () => {
  expect(pitStops(plan({})!)).toEqual([])
  expect(pitStops(plan({ tyreLaps: 8 })!)).toEqual([
    { after: 7, tyres: true },
    { after: 14, tyres: true },
  ])
})
