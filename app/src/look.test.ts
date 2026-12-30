import { expect, test } from 'vitest'
import type { Setting } from './api'
import { unpack } from './car3d/driven'
import { lookAt, poseOf } from './look'
import { controls } from './setup'

const setting = (s: Partial<Setting>): Setting => ({
  id: 'X', kind: 'other', axle: null, side: null, label: null, value: 0, range: null, scale: null,
  clicks: false, choices: [], ...s,
})

test('envoie la caméra sur la pièce réglée', () => {
  const at = (s: Partial<Setting>) => lookAt(controls([setting(s)])[0], '')
  expect(at({ kind: 'wing', axle: 'rear' })).toMatchObject({ place: 'wing', axle: 'rear' })
  expect(at({ kind: 'pressure', axle: 'front', side: 'left' }).place).toBe('top')
  // Un aileron sans place connue ou un réglage inconnu : toute la voiture.
  expect([at({ kind: 'wing' }).place, at({ kind: 'other', label: 'KERS' }).place]).toEqual(['car', 'car'])
  expect(lookAt(undefined, 'brakes').place).toBe('brakes')
})

test('pose la voiture sans jamais sortir des bornes', () => {
  const settings = [
    setting({ kind: 'camber', axle: 'front', value: -35, scale: { offset: 0, factor: 0.1 } }),
    setting({ kind: 'wing', axle: 'rear', value: 3, range: { min: 0, max: 12, step: 1 } }),
    setting({ kind: 'spring', axle: 'front', value: 5, range: { min: 5, max: 5, step: 1 } }),
  ]
  const pose = poseOf(settings, (s) => s.value)
  expect(pose).toMatchObject({ camber: [-7, 0], toe: [0, 0], wing: [0.5, 0.25], spring: [0.5, 0.5], bias: 0.55 })
  expect(JSON.stringify(pose)).not.toContain('null')
  expect(poseOf(settings, () => 99).wing[1]).toBe(1)
})

test('sépare les fichiers de la voiture', () => {
  const bytes = [2, 0, 0, 0, 97, 98, 3, 0, 0, 0, 7, 8, 9, 1, 0, 0, 0, 99, 0, 0, 0, 0]
  const files = unpack(new Uint8Array(bytes).buffer)
  expect(files.map(([name, data]) => [name, [...data]])).toEqual([['ab', [7, 8, 9]], ['c', []]])
  expect(unpack(new ArrayBuffer(0))).toEqual([])
})
