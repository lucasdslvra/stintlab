import { expect, test } from 'vitest'
// @ts-expect-error L'extension Stream Deck est en JavaScript, sans types.
import { drawKey } from '../../connectors/streamdeck/fr.lucasdslvra.stintlab.sdPlugin/key.mjs'

const icon = '<svg xmlns="x"><g stroke="#FFFFFF"/></svg>\n'
const texts = (svg: string) => [...svg.matchAll(/<text[^>]*>([^<]*)/g)].map((found) => found[1])

test('une touche montre sa valeur, sinon son nom', () => {
  const face = { value: '21,4 L', note: '7 tours', tone: 'plain' }
  expect(texts(drawKey('fuel', icon, face, true))).toEqual(['21,4 L', '7 tours'])
  expect(texts(drawKey('fuel', icon, undefined, true))).toEqual(['Essence'])
  // StintLab fermé : une ancienne valeur ne doit pas rester affichée.
  expect(texts(drawKey('fuel', icon, face, false))).toEqual(['Essence'])
  expect(texts(drawKey('hush', icon, { value: '', note: 'Muet', tone: 'alert' }, true))).toEqual(['Muet'])
})

test('la touche ne clignote qu’au tour où rentrer', () => {
  const draw = (tone: string, lit: boolean): string =>
    drawKey('window', icon, { value: 'T14-17', note: 'undercut', tone }, true, lit)
  for (const tone of ['plain', 'alert', 'good']) expect(draw(tone, true)).toBe(draw(tone, false))
  for (const tone of ['alert_now', 'good_now']) expect(draw(tone, true)).not.toBe(draw(tone, false))
  expect(draw('good_now', false)).toBe(draw('good', false))
  expect(new Set(['plain', 'alert', 'good'].map((tone) => draw(tone, false))).size).toBe(3)
})

test('un nom de virage reste dans la touche', () => {
  const name = 'Curva <Grande> & Prima Variante'
  const svg: string = drawKey('losing', icon, { value: '+0,3', note: name, tone: 'plain' }, true)
  expect(texts(svg)[1]).toBe('Curva &lt;Grande&gt; &amp; Prima Variante')
  const sizes = [...svg.matchAll(/font-size="(\d+)"/g)].map((found) => Number(found[1]))
  expect(sizes[1]).toBeLessThan(sizes[0]! / 3)
})
