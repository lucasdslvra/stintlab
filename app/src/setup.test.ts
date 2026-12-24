import { expect, test } from 'vitest'
import type { Garage, Setting } from './api'
import { atLeast, controls, differences, nextName, real, realValue, settingName, showPair, stepped, withUnit } from './setup'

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
