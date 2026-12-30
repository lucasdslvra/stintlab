import { expect, test } from 'vitest'
import type { Snapshot, Trial } from './api'
import { probable } from './help'
import { testPlan } from './plan'
import type { Control } from './setup'
import { check, conditions, firstPair, forConditions, tuningWindow } from './trials'

let id = 0
const trial = (setup_name: string, mean_ms: number, bar: number, extra: Partial<Trial> = {}): Trial => ({
  id: (id += 1), started_at: 0, setup_track: 'mugello', setup_name, valid_laps: 5, best_ms: mean_ms - 200, mean_ms,
  air_temp: 22, road_temp: 30, grip: 0.98, wind: 5, values: { ARB: bar, FUEL: 40 - id }, ...extra,
})
const bar = { settings: [{ id: 'ARB' }] } as Control

test('trouve la zone la plus rapide d’un réglage', () => {
  const list = [trial('a', 90_000, 3), trial('b', 89_500, 2), trial('c', 89_560, 1), trial('b', 89_520, 2)]
  expect(tuningWindow(list, bar)).toEqual([
    { value: 1, ms: 89_560, stints: 1, best: true },
    { value: 2, ms: 89_510, stints: 2, best: true },
    { value: 3, ms: 90_000, stints: 1, best: false },
  ])
  expect(tuningWindow([list[0]!, trial('x', 80_000, 1, { valid_laps: 2 })], bar)).toEqual([])
})

test('propose un setup selon la température', () => {
  const list = [trial('chaud', 90_000, 1, { road_temp: 40 }), trial('froid', 89_000, 2, { road_temp: 20 }), trial('chaud', 91_000, 1, { road_temp: 45 })]
  expect(forConditions(list, 38)).toEqual({ setup: { track: 'mugello', name: 'chaud' }, tested: 40, ms: 90_000 })
  expect(forConditions(list, 30)).toBeNull()
  expect(conditions(list).get('mugello/chaud')).toMatchObject({ from: 40, to: 45 })
})

test('vérifie un gain en revenant à l’ancien setup', () => {
  const [a, b] = [trial('a', 90_000, 3), trial('b', 89_600, 2)]
  const back = trial('a', 90_100, 3)
  expect(check([b, a], a.id, b.id)).toEqual({ state: 'missing' })
  expect(check([back, b, a], a.id, b.id)).toEqual({ state: 'confirmed', stint: back, gain: 450 })
  const quicker = trial('a', 89_500, 3)
  expect(check([quicker, b, a], a.id, b.id)).toMatchObject({ state: 'doubtful', gain: 150 })
  // Une piste plus chaude au retour ne prouve rien.
  expect(check([{ ...back, road_temp: 40 }, b, a], a.id, b.id)).toEqual({ state: 'missing' })
})

test('choisit les stints à comparer', () => {
  const [a, b, again] = [trial('a', 90_000, 3), trial('b', 89_600, 2), trial('a', 90_100, 3)]
  expect(firstPair([])).toEqual([])
  expect(firstPair([b, a])).toEqual([a, b])
  expect(firstPair([again, b, a])).toEqual([a, b])
  // Un stint roulé dans les mêmes conditions passe avant un plus récent.
  const green = trial('c', 91_000, 1, { grip: 0.95 })
  expect(firstPair([b, green, a])).toEqual([a, b])
  expect(tuningWindow([b, green, a], bar).map((s) => s.value)).toEqual([2, 3])
  // Le retour à l'ancien setup vient de commencer.
  const started = { ...again, valid_laps: 1 }
  expect(firstPair([started, b, a])).toEqual([b, started])
})

test('dit l’effet probable d’un changement', () => {
  const change = { key: '', name: '', kind: 'anti_roll', from: '', to: '', move: { kind: 'anti_roll', axle: 'front', up: true } } as const
  expect(probable(change)?.cost).toBe('Plus de sous-virage.')
  expect(probable({ ...change, kind: 'toe', move: { kind: 'toe', axle: 'front', up: true } })).toBeNull()
  expect(probable({ ...change, kind: 'other', move: { kind: 'other', axle: null, up: true } })).toBeNull()
})

test('suit le plan de la sortie', () => {
  const at = (statuses: string[], stint: object = {}) =>
    testPlan({
      setup: 'stint-02', session: { kind: 'practice' }, live: { in_pit: statuses.length === 0 },
      stint: { laps: statuses.map((status) => ({ status })), warm_up: 2, valid: 0, target: 5, state: 'running', ...stint },
    } as unknown as Snapshot).map((s) => s.state)
  expect(at([])).toEqual(['now', 'next', 'next', 'next'])
  expect(at(['out_lap'])).toEqual(['done', 'now', 'next', 'next'])
  expect(at(['out_lap', 'warm_up'])).toEqual(['done', 'done', 'now', 'next'])
  expect(at(['out_lap', 'warm_up'], { state: 'done', valid: 5 })).toEqual(['done', 'done', 'done', 'now'])
  // Départ en piste : pas de tours de chauffe à faire.
  expect(at(['partial'])).toEqual(['done', 'now', 'next'])
})
