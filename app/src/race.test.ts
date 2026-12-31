import { expect, test } from 'vitest'
import { NO_RULES, pitStops, run, stopNow, strategies, type RacePlan, type Rules } from './race'

type Loose = Partial<Omit<RacePlan, 'rules'>> & { rules?: Partial<Rules> }

const race = ({ rules, ...p }: Loose): RacePlan => ({
  length: { laps: 20 }, extraLap: false, lapMs: 90_000, wearMs: 0, weightMs: 0, perLap: 2.5, spare: 1, tank: 100,
  tyreLaps: null, laneMs: 25_000, tyreMs: 5_000, literMs: 0, driverMs: 10_000, together: false, coldMs: 0,
  ...p, rules: { ...NO_RULES, ...rules },
})
const best = (p: Loose) => strategies(race(p)).options[0]!
const cuts = (p: Loose) => best(p).stops.map((s) => s.after)

test('course d’une traite', () => {
  const s = best({})
  expect(s.relays).toEqual([{ laps: 20, fuel: 53, tyres: false, driver: false }])
  expect([s.laps, s.stops, s.totalMs, s.behindMs]).toEqual([20, [], 1_800_000, 0])
})

test('s’arrête quand le réservoir est trop petit', () => {
  const s = best({ tank: 30 })
  expect(s.relays.map((r) => [r.laps <= 11, r.tyres])).toEqual([[true, false], [true, false]])
  expect(s.relays.reduce((sum, r) => sum + r.laps, 0)).toBe(20)
  expect(s.totalMs).toBe(1_825_000)
  expect(strategies(race({ tank: 4 })).options).toEqual([])
})

test('change les pneus seulement quand il le faut', () => {
  expect(best({ tyreLaps: 8 }).relays.map((r) => r.tyres)).toEqual([false, true, true])
  // Trois relais d'essence, mais un train de pneus en tient deux.
  const s = best({ tank: 20, tyreLaps: 15 })
  expect(s.relays.filter((r) => r.tyres)).toHaveLength(1)
})

test('l’usure décide du nombre d’arrêts', () => {
  // Un arrêt à mi-course rapporte 100 fois l'usure d'un tour, et coûte 30 s.
  expect(cuts({ wearMs: 200 })).toEqual([])
  expect(cuts({ wearMs: 400 })).toEqual([10])
  const close = strategies(race({ wearMs: 310 }))
  expect([close.options[0]!.stops.length, close.sure]).toEqual([1, false])
  expect(strategies(race({ wearMs: 30 })).sure).toBe(true)
})

test('une course en minutes finit le tour commencé', () => {
  expect(best({ length: { minutes: 30 } }).laps).toBe(20)
  expect(best({ length: { minutes: 31 } }).laps).toBe(21)
  expect(best({ length: { minutes: 31 }, extraLap: true }).laps).toBe(22)
  // Un arrêt prend du temps : deux tours de moins.
  expect(best({ length: { minutes: 60 }, tank: 60, laneMs: 180_000 }).laps).toBe(38)
})

test('respecte le règlement', () => {
  const one = best({ rules: { stops: 1, window: [5, 8] } })
  expect(one.stops).toHaveLength(1)
  expect(one.stops[0]!.after).toBeGreaterThanOrEqual(5)
  expect(one.stops[0]!.after).toBeLessThanOrEqual(8)
  expect(one.stops[0]!.window).toEqual([5, 8])
  expect(best({ rules: { tyreChanges: 1 } }).relays.map((r) => r.tyres)).toEqual([false, true])

  const crew = best({ rules: { driverChanges: 1 } })
  expect([crew.relays[1]!.driver, crew.stops[0]!.lostMs]).toEqual([true, 35_000])
  // Au plus 12 minutes au volant, soit 8 tours : trois relais.
  const short = best({ rules: { driverMinutes: 12 } })
  expect(short.relays.map((r) => r.driver)).toEqual([false, true, true])
  expect(Math.max(...short.relays.map((r) => r.laps))).toBeLessThanOrEqual(8)
  // L'usure allonge le relais : huit tours n'y tiennent plus.
  expect(Math.max(...best({ wearMs: 100, rules: { driverMinutes: 12 } }).relays.map((r) => r.laps))).toBe(7)

  expect(best({ rules: { refuel: 'forbidden', stops: 1 } }).relays.map((r) => r.fuel)).toEqual([53, 0])
  expect(strategies(race({ tank: 40, rules: { refuel: 'forbidden' } })).options).toEqual([])
  expect(best({ rules: { refuel: 'required' }, literMs: 500 }).relays[1]!.fuel).toBeGreaterThan(0)
  const timed = best({ length: { minutes: 60 }, rules: { stops: 1, window: [25, 35] } }).stops[0]!.atMs / 60_000
  expect(timed).toBeGreaterThanOrEqual(25)
  expect(timed).toBeLessThanOrEqual(35)
})

test('compte les travaux l’un après l’autre ou en même temps', () => {
  const work = { literMs: 1_000, rules: { tyreChanges: 1, driverChanges: 1 }, tank: 30, weightMs: 200 }
  const lost = (together: boolean) => best({ ...work, together }).stops[0]!
  const litres = best(work).relays[1]!.fuel
  // Les litres affichés sont arrondis au-dessus.
  expect(Math.abs(lost(false).lostMs - 40_000 - litres * 1_000)).toBeLessThan(1_000)
  expect(lost(true).lostMs).toBeLessThan(lost(false).lostMs)
})

test('repart d’une course déjà commencée', () => {
  const from = { laps: 8, fuel: 15, age: 8, stops: 0, ms: 720_000 }
  const s = best({ from, tank: 60 })
  // 15 L font cinq tours et la marge.
  expect(s.stops).toHaveLength(1)
  expect(s.stops[0]!.after).toBeLessThanOrEqual(13)
  expect(s.relays.reduce((sum, r) => sum + r.laps, 0)).toBe(12)
  expect(stopNow(race({ from, tank: 60 }), s)).toBe(0)
  expect(stopNow(race({ from, tank: 60, rules: { stops: 1, window: [12, 15] } }), s)).toBeNull()
  // L'arrêt obligatoire est déjà fait.
  expect(best({ from: { ...from, fuel: 40, stops: 1 }, rules: { stops: 1 } }).stops).toEqual([])
})

test('trouve aussi bien, à 0,2 s près qu’en essayant tout', () => {
  let seed = 7
  const pick = (a: number, b: number) => a + ((seed = (seed * 16_807) % 2_147_483_647) / 2_147_483_647) * (b - a)
  for (let n = 0; n < 40; n++) {
    const laps = Math.round(pick(8, 26))
    const p = race({
      length: { laps }, wearMs: pick(0, 900), weightMs: pick(0, 40), perLap: pick(1.5, 4), tank: pick(25, 90),
      literMs: pick(0, 700), coldMs: pick(0, 3_000), together: pick(0, 1) > 0.5, tyreLaps: pick(0, 1) > 0.5 ? Math.round(pick(8, 20)) : null,
      rules: { stops: Math.round(pick(0, 2)), window: pick(0, 1) > 0.5 ? [4, Math.round(laps * 0.6)] : null, tyreChanges: Math.round(pick(0, 1)) },
    })
    const found = strategies(p).options
    for (const o of found.filter((o) => o.stops.length > 0 && o.stops.length <= 3)) {
      const at = o.stops.map((s) => s.after)
      const others = every(laps, at.length).map((c) => run(p, laps, c)).filter((r) => r.ok).map((r) => r.totalMs)
      expect(o.totalMs).toBeLessThanOrEqual(Math.min(...others) + 200)
    }
  }
})

function every(laps: number, count: number, from = 1): number[][] {
  if (count === 0) return [[]]
  const out: number[][] = []
  for (let c = from; c < laps; c++) for (const rest of every(laps, count - 1, c + 1)) out.push([c, ...rest])
  return out
}

test('la marge d’essence entamée n’empêche pas de rentrer', () => {
  // Il reste un tour d'essence : la marge, car l'arrêt prévu est passé.
  const from = { laps: 11, fuel: 2.5, age: 11, stops: 0, ms: 990_000 }
  const plan = race({ from })
  const [s] = strategies(plan).options
  expect(s!.stops.map((x) => x.after)).toEqual([12])
  // Huit tours à finir et la marge à remettre.
  expect(s!.relays[1]!.fuel).toBe(Math.ceil(9 * 2.5))
  expect(stopNow(plan, s!)).toBe(0)
  expect(strategies(race({ from: { ...from, fuel: 2 } })).options).toEqual([])
})

test('donne les arrêts à annoncer', () => {
  expect(pitStops(best({}))).toEqual([])
  const option = best({ tyreLaps: 8 })
  const announced = pitStops(option)
  expect(announced.map((s) => s.after)).toEqual(option.stops.map((s) => s.after))
  expect(announced.map((s) => s.tyres)).toEqual([true, true])
  expect(announced[0]!.lost_ms).toBe(option.stops[0]!.lostMs)
})
