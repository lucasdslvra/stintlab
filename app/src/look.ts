import type { Axle, Kind, Setting } from './api'
import type { Place, Pose } from './car3d/scene'
import { real, type Control } from './setup'

/** Où va la caméra de l'écran Régler, et ce qu'on y lit. */
export interface Look {
  place: Place
  axle: Axle | null
  title: string
  note: string
}

const PLACE: Record<Kind, Place> = {
  compound: 'top', pressure: 'top', camber: 'camber', toe: 'toe', anti_roll: 'anti_roll', spring: 'spring',
  ride_height: 'ride_height', packer: 'bump_stop', bump_stop: 'bump_stop', slow_bump: 'damper', fast_bump: 'damper',
  slow_rebound: 'damper', fast_rebound: 'damper', diff_power: 'diff', diff_coast: 'diff', diff_preload: 'diff',
  wing: 'wing', brake_bias: 'brakes', brake_power: 'brakes', abs: 'brakes', gear: 'gearbox', final_gear: 'gearbox',
  fuel: 'fuel', traction_control: 'diff', engine_limiter: 'car', other: 'car',
}

const NOTE: Partial<Record<Place, string>> = {
  camber: 'Angle doublé pour être visible. Pointillés : la verticale.',
  toe: 'Sens et amplitude indicatifs. Pointillés : tout droit.',
  ride_height: 'En bleu, l’espace sous le châssis. Amplitude indicative.',
  brakes: 'Plus un disque est bleu, plus il freine.',
}

/** Une famille sans réglage montre quand même sa pièce. */
const EMPTY: Record<string, [Place, string]> = {
  tyres: ['top', 'Pneus'], geometry: ['camber', 'Géométrie'], suspension: ['suspension', 'Suspension'],
  dampers: ['damper', 'Amortisseurs'], diff: ['diff', 'Différentiel'], aero: ['wing', 'Aéro'],
  brakes: ['brakes', 'Freins'], gears: ['gearbox', 'Boîte de vitesses'], fuel: ['fuel', 'Réservoir'],
}

export function lookAt(control: Control | undefined, group: string): Look {
  if (!control) {
    const [place, title] = EMPTY[group] ?? ['car', 'Voiture']
    return { place, axle: null, title, note: '' }
  }
  const { kind, name, settings } = control
  const axle = settings[0]!.axle
  // Un aileron sans place connue : on montre toute la voiture plutôt que le mauvais.
  const place = kind === 'wing' && !axle ? 'car' : PLACE[kind]
  return { place, axle, title: name, note: NOTE[place] ?? '' }
}

/** La voiture telle qu'elle est réglée. Le milieu quand un réglage manque. */
export function poseOf(settings: Setting[], valueOf: (s: Setting) => number): Pose {
  const find = (kind: Kind, axle?: Axle) => settings.find((s) => s.kind === kind && (!axle || s.axle === axle))
  const share = (s: Setting | undefined, other = 0.5) => {
    if (!s?.range || s.range.max <= s.range.min) return other
    return Math.min(1, Math.max(0, (valueOf(s) - s.range.min) / (s.range.max - s.range.min)))
  }
  const both = (kind: Kind): [number, number] => [share(find(kind, 'front')), share(find(kind, 'rear'))]
  const camber = (axle: Axle) => {
    const s = find('camber', axle)
    return s ? Math.min(10, Math.max(-20, real(s, valueOf(s)) * 2)) : 0
  }
  const toe = (axle: Axle) => {
    const s = find('toe', axle)
    if (!s?.range) return 0
    const most = Math.max(Math.abs(real(s, s.range.min)), Math.abs(real(s, s.range.max))) || 1
    return (-real(s, valueOf(s)) / most) * 8
  }
  const bias = find('brake_bias')
  return {
    camber: [camber('front'), camber('rear')],
    toe: [toe('front'), toe('rear')],
    height: both('ride_height'),
    spring: both('spring'),
    bar: both('anti_roll'),
    wing: both('wing'),
    bias: bias ? Math.min(1, Math.max(0, real(bias, valueOf(bias)) / 100)) : 0.55,
    fuel: share(find('fuel')),
  }
}
