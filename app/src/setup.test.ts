import { expect, test } from 'vitest'
import type { Garage, LockedSetting, Setting, Setup } from './api'
import {
  atLeast, attempts, controls, differences, fixedOf, movesOf, nextName, real, realValue, settingName, showPair, stepped, withUnit,
} from './setup'

const setting = (s: Partial<Setting>): Setting => ({
  id: 'X', kind: 'other', axle: null, side: null, label: null, value: 0, range: null, scale: null,
  clicks: false, choices: [], ...s,
})
const camber = (side: 'left' | 'right', value: number) =>
  setting({
    id: side === 'left' ? 'CAMBER_LF' : 'CAMBER_RF', kind: 'camber', axle: 'front', side, value,
    range: { min: -50, max: 0, step: 1 }, scale: { offset: 0, factor: 0.1 },
  })
const bar = setting({
  id: 'ARB_FRONT', kind: 'anti_roll', axle: 'front', value: 2, clicks: true,
  range: { min: 0, max: 4, step: 1 }, scale: { offset: 25_500, factor: 4_500 },
})

test('affiche les valeurs comme dans le jeu', () => {
  expect(withUnit(camber('left', -35))).toBe('−3,5°')
  expect(withUnit(bar)).toBe('2\u00a0clics')
  expect(realValue(bar)).toMatch(/^34\s500$/)
  const gear = setting({ id: 'INTERNAL_GEAR_2', kind: 'gear', value: 1, clicks: true, choices: ['2.692', '2.357'] })
  expect([settingName(gear), withUnit(gear)]).toEqual(['Rapport 1', '2,357'])
})

test('réunit les deux roues d’un essieu', () => {
  const [both, single] = controls([camber('left', -35), camber('right', -30), bar])
  expect(both!.name).toBe('Carrossage avant')
  expect(showPair(both!.settings, (s) => s.value)).toBe('−3,5 / −3,0')
  expect(single!.settings).toHaveLength(1)
})

const wheel = (kind: Setting['kind'], id: string, more: Partial<Setting> = {}) =>
  setting({
    id, kind, axle: id.includes('F') ? 'front' : 'rear', side: id.includes('L') ? 'left' : 'right', value: 20,
    range: { min: 15, max: 30, step: 1 }, ...more,
  })
const four = ['LF', 'RF', 'LR', 'RR'].map((id) => wheel('pressure', id))

test('règle chaque pneu à part', () => {
  expect(controls(four).map((c) => c.name)).toEqual([
    'Pression avant gauche', 'Pression avant droit', 'Pression arrière gauche', 'Pression arrière droit',
  ])
  const all = differences(four, (id) => (id === 'RR' ? 19 : 21))
  // Quatre lignes, mais un seul essai.
  expect([all.length, attempts(all)]).toEqual([4, 1])
  // L'arrière a bougé dans les deux sens : rien à retenir.
  expect(movesOf(all)).toEqual([{ kind: 'pressure', axle: 'front', up: true }])
  const more = differences([...four, bar], (id) => (id === 'LF' ? 21 : id === 'ARB_FRONT' ? 1 : undefined))
  expect(attempts(more)).toBe(2)
})

test('sépare les deux côtés quand leurs limites diffèrent', () => {
  const springs = [wheel('spring', 'LR', { range: { min: 0, max: 100, step: 25 } }), wheel('spring', 'RR', { range: { min: 0, max: 96, step: 24 } })]
  expect(controls(springs).map((c) => c.name)).toEqual(['Ressorts arrière, côté gauche', 'Ressorts arrière, côté droit'])
})

test('dit ce que la voiture ne laisse pas régler', () => {
  const locked: LockedSetting[] = [
    { id: 'TYRES', kind: 'compound', axle: null, label: 'Slicks', why: 'one_choice' },
    { id: 'KERS', kind: 'other', axle: null, label: 'Récupération', why: 'no_limits' },
  ]
  const gear = (n: number) => setting({ id: `INTERNAL_GEAR_${n + 1}`, kind: 'gear' })
  const setup: Setup = {
    settings: [...four, bar, gear(1), gear(3), setting({ id: 'WING_1', kind: 'wing' })],
    locked, limits_known: true, ideal_pressure: null,
  }
  const fixed = fixedOf(setup)
  const why = (name: string) => fixed.find((f) => f.name === name)?.why
  expect(why('Gomme')).toBe('un seul choix, Slicks')
  expect(why('Récupération')).toBe('la voiture ne donne pas ses limites')
  expect(['Barre antiroulis arrière', 'Carrossage avant et arrière', 'Rapport 2', 'ABS'].map(why)).toEqual(['', '', '', ''])
  // La place de cet aileron est inconnue : on n'affirme pas qu'il en manque un.
  expect(fixed.filter((f) => /Aileron|Pression|Rapport [13]/.test(f.name))).toEqual([])
  expect(fixedOf({ ...setup, limits_known: false })).toEqual([])
})

test('liste ce qui change', () => {
  const from = [camber('left', -35), camber('right', -35), bar]
  expect(differences(from, () => undefined)).toEqual([])
  const [change, ...rest] = differences(from, (id) => (id === 'ARB_FRONT' ? 1 : undefined))
  expect(rest).toEqual([])
  expect(change).toMatchObject({
    from: '2\u00a0clics', to: '1\u00a0clics', move: { kind: 'anti_roll', axle: 'front', up: false },
  })
})

test('met assez d’essence, dans l’unité du fichier', () => {
  const litres = setting({ kind: 'fuel', range: { min: 5, max: 60, step: 5 } })
  expect([12, 15, 80, 0].map((l) => atLeast(litres, l))).toEqual([15, 15, 60, 5])
  const clicks = setting({ kind: 'fuel', clicks: true, range: { min: 0, max: 20, step: 1 }, scale: { offset: 10, factor: 5 } })
  expect([atLeast(clicks, 32), real(clicks, 5)]).toEqual([5, 35])
  expect(atLeast(setting({ kind: 'fuel' }), 30)).toBeNull()
})

test('reste dans les limites', () => {
  expect(stepped(bar, 4, 1)).toBe(4)
  expect(stepped(bar, 1, -1)).toBe(0)
  // 58 n'est pas sur un cran en partant de 40 de 7 en 7.
  const spring = setting({ range: { min: 40, max: 58, step: 7 } })
  expect([stepped(spring, 47, 1), stepped(spring, 54, 1), stepped(spring, 54, 9), stepped(spring, 47, -9)]).toEqual([54, 54, 54, 40])
  // Une valeur hors limites y revient.
  expect([stepped(spring, 10, 1), stepped(spring, 90, -1)]).toEqual([40, 58])
})

test('propose un nom libre', () => {
  const garage = (active: string | null, names: string[]): Garage => ({
    car_name: '', track_name: '', track: 'mugello',
    files: names.map((name) => ({ track: 'mugello', name, modified: 0 })),
    active: active === null ? null : { track: 'mugello', name: active },
  })
  expect(nextName(garage('stint-01', ['stint-01', 'Stint-02']))).toBe('stint-03')
  expect(nextName(garage('quali', []))).toBe('quali-02')
  expect(nextName(garage('last', ['last']))).toBe('stint-01')
  expect(nextName(garage(null, []))).toBe('stint-01')
})
