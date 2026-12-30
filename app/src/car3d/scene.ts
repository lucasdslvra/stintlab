import {
  NeutralToneMapping, BoxGeometry, BufferGeometry, CanvasTexture, CatmullRomCurve3, Color, CylinderGeometry, DataTexture,
  DoubleSide, ExtrudeGeometry, FrontSide, Group, LatheGeometry, Line, LineBasicMaterial, LineDashedMaterial,
  Mesh, MeshBasicMaterial, MeshStandardMaterial, Object3D, PerspectiveCamera, PlaneGeometry, PMREMGenerator, Scene, Shape,
  SphereGeometry, SRGBColorSpace, TubeGeometry, Vector2, Vector3, WebGLRenderer, type Material, type Texture,
} from 'three'
import type { Axle } from '../api'
import type { RealCar } from './kn5'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { RoundedBoxGeometry } from 'three/addons/geometries/RoundedBoxGeometry.js'

/**
 * La voiture de l'écran Régler.
 * Carrosserie générique : « Car Concept » d'Eric Chadwick, © DGG, CC BY 4.0,
 * modifiée (matières réunies, logos et textures retirés). Aileron, lame,
 * suspensions, transmission, réservoir et arceau sont faits ici.
 */

/** Mètres. Avant vers +z, haut vers +y, gauche vers +x. */
const FRONT = 1.49
const REAR = -1.315
const TRACK = 0.985
const HUB = 0.385
const HALF_TYRE = 0.15

export type Place =
  | 'top' | 'camber' | 'toe' | 'anti_roll' | 'spring' | 'ride_height' | 'bump_stop' | 'damper' | 'suspension'
  | 'diff' | 'gearbox' | 'wing' | 'brakes' | 'fuel' | 'car'

/** Ce que la voiture montre. Les angles sont en degrés, le reste de 0 à 1. */
export interface Pose {
  camber: [front: number, rear: number]
  toe: [front: number, rear: number]
  height: [front: number, rear: number]
  spring: [front: number, rear: number]
  bar: [front: number, rear: number]
  wing: [front: number, rear: number]
  bias: number
  fuel: number
}

export interface Car3D {
  focus(place: Place, axle?: Axle | null, animate?: boolean): void
  pose(next: Partial<Pose>, animate?: boolean): void
  /** Températures intérieur, milieu, extérieur des quatre pneus, en °C. */
  tyres(temps: [number, number, number][] | null): void
  recentre(): void
  /** La voiture lue dans le jeu, ou `null` pour la voiture générique. */
  show(real: RealCar | null): void
  dispose(): void
}

interface Shot {
  at: [number, number, number]
  /** Angle autour de la voiture depuis l'avant, puis depuis la verticale, en degrés. */
  yaw: number
  tilt: number
  far: number
  xray?: boolean
  /** Pneus colorés selon leur température. */
  warm?: boolean
  lit?: string[]
}

function shot(place: Place, axle: Axle): Shot {
  const f = axle === 'front'
  const z = f ? FRONT : REAR
  const a = f ? 'F' : 'R'
  switch (place) {
    case 'top': return { at: [0, 0.4, 0.22], yaw: 180, tilt: 0.05, far: 11.5, xray: true, warm: true }
    case 'camber': return { at: [0, 0.42, z], yaw: f ? 0 : 180, tilt: 86, far: 5.4, xray: true }
    case 'toe': return { at: [0, 0.4, z], yaw: 180, tilt: 0.05, far: 6.2, xray: true }
    case 'anti_roll': return { at: [0, 0.32, f ? z + 0.15 : z - 0.1], yaw: f ? 28 : 152, tilt: 52, far: 4.4, xray: true, lit: ['arb' + a] }
    case 'spring': return { at: [0.5, 0.48, z], yaw: f ? -28 : 208, tilt: 70, far: 2.3, xray: true, lit: ['spring' + a] }
    case 'damper': return { at: [0.5, 0.48, z], yaw: f ? -28 : 208, tilt: 70, far: 2.3, xray: true, lit: ['damper' + a] }
    case 'bump_stop': return { at: [0.5, 0.48, z], yaw: f ? -28 : 208, tilt: 70, far: 1.9, xray: true, lit: ['stop' + a] }
    case 'suspension': return { at: [0, 0.35, 0.1], yaw: 38, tilt: 58, far: 9, xray: true, lit: ['springF', 'springR', 'damperF', 'damperR', 'arbF', 'arbR'] }
    case 'ride_height': return { at: [0, 0.38, f ? 1.35 : -1.2], yaw: 90, tilt: 87, far: 5.6, lit: ['gap' + a] }
    case 'diff': return { at: [0, 0.38, REAR], yaw: 212, tilt: 58, far: 3.4, xray: true, lit: ['diff'] }
    case 'gearbox': return { at: [0, 0.38, -0.95], yaw: 128, tilt: 55, far: 3.8, xray: true, lit: ['gearbox'] }
    case 'wing': return f
      ? { at: [0, 0.25, 2.15], yaw: 32, tilt: 70, far: 5, lit: ['splitter'] }
      : { at: [0, 1.14, -1.75], yaw: 146, tilt: 68, far: 4, lit: ['wing'] }
    case 'brakes': return { at: [0, 0.35, 0.1], yaw: 52, tilt: 60, far: 8.6, xray: true, lit: ['discF', 'discR'] }
    case 'fuel': return { at: [0, 0.4, -0.3], yaw: 58, tilt: 58, far: 5, xray: true, lit: ['tank'] }
    case 'car': return { at: [0, 0.5, 0.05], yaw: 38, tilt: 72, far: 9 }
  }
}

const FOV = 26
const MOVE_MS = 850
const ACCENT = new Color('#3f86ea')
const rad = (deg: number) => (deg * Math.PI) / 180
const ease = (t: number) => (t < 0.5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2)
const mix = (a: number, b: number, t: number) => a + (b - a) * t

/** Du froid au très chaud. Ce n'est pas un jugement : AC1 ne donne pas la température idéale. */
const HEAT: [number, string][] = [[50, '#4a6a86'], [75, '#8c9094'], [90, '#d2a84a'], [105, '#e2702f'], [120, '#d8352b']]
export function heat(temp: number): Color {
  const i = Math.max(1, HEAT.findIndex(([t]) => t >= temp))
  const [a, b] = temp >= 120 ? [HEAT[4]!, HEAT[4]!] : [HEAT[i - 1]!, HEAT[i]!]
  const k = b[0] === a[0] ? 0 : Math.min(1, Math.max(0, (temp - a[0]) / (b[0] - a[0])))
  return new Color(a[1]).lerp(new Color(b[1]), k)
}

/** Studio sombre : deux boîtes à lumière et un rebord, reflétés par la carrosserie. */
export function studio(renderer: WebGLRenderer) {
  const room = new Scene()
  const box = new BoxGeometry()
  const light = (at: [number, number, number], size: [number, number, number], power: number, tint = '#ffffff') => {
    const m = new Mesh(box, new MeshBasicMaterial({ color: new Color(tint).multiplyScalar(power) }))
    m.position.set(...at)
    m.scale.set(...size)
    room.add(m)
  }
  const walls = new Mesh(box, new MeshBasicMaterial({ color: '#17191b', side: 2 }))
  walls.scale.setScalar(20)
  room.add(walls)
  light([0, 8, 0], [2.4, 0.1, 13], 9)
  light([5.5, 6, 0], [0.7, 0.1, 12], 7, '#f3f6fa')
  light([-5.5, 6, 0], [0.7, 0.1, 12], 7, '#f3f6fa')
  light([9, 2.4, 0], [0.1, 1.2, 14], 2.6)
  light([-9, 2.4, 0], [0.1, 1.2, 14], 2.6)
  light([0, 2.6, 9], [9, 1, 0.1], 2.6)
  light([0, 2.6, -9], [9, 1, 0.1], 2.6)
  light([0, -9, 0], [18, 0.1, 18], 0.1)
  const pmrem = new PMREMGenerator(renderer)
  const map = pmrem.fromScene(room, 0.015)
  pmrem.dispose()
  room.traverse((o) => o instanceof Mesh && (o.material as Material).dispose())
  box.dispose()
  return map
}

/** Carrosserie qui devient transparente de face et garde ses contours. */
function shell(m: MeshStandardMaterial, amount: { value: number }, flat: { value: number }, solid = true) {
  const before = m.onBeforeCompile
  m.onBeforeCompile = (s, r) => {
    before.call(m, s, r)
    s.uniforms.uGhost = amount
    s.uniforms.uFlat = flat
    s.fragmentShader = s.fragmentShader
      .replace('#include <common>', '#include <common>\nuniform float uGhost;\nuniform float uFlat;')
      .replace(
        '#include <opaque_fragment>',
        `#include <opaque_fragment>
        float edge = pow(1.0 - abs(dot(normalize(normal), normalize(vViewPosition))), 2.2);
        gl_FragColor.rgb = mix(gl_FragColor.rgb, vec3(0.50, 0.56, 0.62), uGhost * 0.75);
        gl_FragColor.a = mix(${solid ? '1.0' : 'gl_FragColor.a'}, 0.10 + 0.13 * uFlat + 0.55 * edge, uGhost);`,
      )
  }
  m.customProgramCacheKey = () => `coque ${solid} ${m.userData.paint === true}`
  return m
}

const PLAIN = new DataTexture(new Uint8Array([255, 255, 255, 0]), 1, 1)
PLAIN.needsUpdate = true

/** Livrée d'Assetto Corsa : une seconde texture, posée là où l'alpha de la première est vide. */
export function paint(m: MeshStandardMaterial, detail: Texture, repeat: number) {
  m.map ??= PLAIN
  m.userData.paint = true
  m.onBeforeCompile = (s) => {
    s.uniforms.uDetail = { value: detail }
    s.uniforms.uRepeat = { value: repeat }
    s.fragmentShader = s.fragmentShader
      .replace('#include <map_pars_fragment>', '#include <map_pars_fragment>\nuniform sampler2D uDetail;\nuniform float uRepeat;')
      .replace('#include <map_fragment>', `vec4 base = texture2D(map, vMapUv);
        diffuseColor.rgb *= base.rgb * mix(texture2D(uDetail, vMapUv * uRepeat).rgb, vec3(1.0), base.a);`)
  }
  m.customProgramCacheKey = () => 'peinture'
}

const tube = (points: number[][], radius: number, segments = 24) =>
  new TubeGeometry(new CatmullRomCurve3(points.map(([x, y, z]) => new Vector3(x, y, z)), false, 'catmullrom', 0.25), segments, radius, 10)

/** Cylindre entre deux points. */
function rod(from: Vector3, to: Vector3, radius: number, material: Material, top = radius) {
  const m = new Mesh(new CylinderGeometry(top, radius, from.distanceTo(to), 20), material)
  m.position.copy(from).add(to).multiplyScalar(0.5)
  m.quaternion.setFromUnitVectors(new Vector3(0, 1, 0), to.clone().sub(from).normalize())
  return m
}

/** Ressort le long de y, longueur 1. */
function coil(turns: number, radius: number, wire: number) {
  const pts: Vector3[] = []
  const n = turns * 18
  for (let i = 0; i <= n; i += 1) {
    const a = (i / 18) * Math.PI * 2
    pts.push(new Vector3(Math.cos(a) * radius, i / n, Math.sin(a) * radius))
  }
  return new TubeGeometry(new CatmullRomCurve3(pts), n, wire, 7)
}

function ribbon(points: [number, number][], thickness: number, bevel = 0.004) {
  const s = new Shape(points.map(([x, y]) => new Vector2(x, y)))
  return new ExtrudeGeometry(s, { depth: thickness, bevelEnabled: bevel > 0, bevelSize: bevel, bevelThickness: bevel, bevelSegments: 2, curveSegments: 12 })
}

/** Profil d'aileron, bord d'attaque en 0, corde vers -z, creux vers le haut. */
function airfoil(chord: number, thick: number, camber: number): [number, number][] {
  const up: [number, number][] = []
  const down: [number, number][] = []
  for (let i = 0; i <= 18; i += 1) {
    const x = (1 - Math.cos((i / 18) * Math.PI)) / 2
    const t = 5 * thick * (0.2969 * Math.sqrt(x) - 0.126 * x - 0.3516 * x * x + 0.2843 * x ** 3 - 0.1015 * x ** 4)
    const c = -camber * 4 * x * (1 - x)
    up.push([x * chord, (c + t) * chord])
    down.unshift([x * chord, (c - t) * chord])
  }
  return [...up, ...down.slice(1, -1)]
}

export async function createCar(canvas: HTMLCanvasElement, model: ArrayBuffer, onDraw?: (wheels: [number, number][]) => void): Promise<Car3D> {
  const renderer = new WebGLRenderer({ canvas, antialias: true, alpha: true, powerPreference: 'low-power' })
  renderer.setPixelRatio(Math.min(devicePixelRatio, 2))
  renderer.outputColorSpace = SRGBColorSpace
  renderer.toneMapping = NeutralToneMapping
  renderer.toneMappingExposure = 0.95
  const scene = new Scene()
  const env = studio(renderer)
  scene.environment = env.texture
  const camera = new PerspectiveCamera(FOV, 1, 0.1, 60)

  /** Où sont les roues et la caisse de la voiture affichée. */
  const GENERIC = {
    z: [FRONT, REAR] as [number, number], x: [TRACK, TRACK] as [number, number], y: [HUB, HUB] as [number, number],
    r: [HUB, HUB] as [number, number], w: [HALF_TYRE * 2, HALF_TYRE * 2] as [number, number],
    nose: 2.5, tail: -2.03, side: 1.11, floor: 0.115, wing: [1.32, -1.8] as [number, number],
  }
  let at = GENERIC
  /** Un point de la voiture générique, reporté sur celle qui est affichée. */
  const along = (z: number) => {
    if (z > FRONT) return mix(at.z[0], at.nose, (z - FRONT) / (GENERIC.nose - FRONT))
    if (z < REAR) return mix(at.z[1], at.tail, (z - REAR) / (GENERIC.tail - REAR))
    return mix(at.z[1], at.z[0], (z - REAR) / (FRONT - REAR))
  }

  /* ---------- matières ---------- */
  const ghost = { value: 0 }
  /** Vue du dessus : la silhouette doit rester lisible sans ses contours. */
  const flat = { value: 0 }
  const std = (color: string, metalness: number, roughness: number, more = {}) => new MeshStandardMaterial({ color, metalness, roughness, ...more })
  const skin = {
    paint: shell(std('#7d8790', 0.75, 0.33), ghost, flat),
    trim: shell(std('#191b1d', 0.3, 0.42), ghost, flat),
    glass: shell(std('#07090a', 0.4, 0.08), ghost, flat),
    under: shell(std('#0d0e0f', 0.2, 0.75), ghost, flat),
    lamp: shell(std('#dfe6ec', 0.1, 0.2, { emissive: '#aebac4', emissiveIntensity: 0.7 }), ghost, flat),
    tail: shell(std('#5a1512', 0.1, 0.3, { emissive: '#7a1712', emissiveIntensity: 0.6 }), ghost, flat),
  }
  let veiled: MeshStandardMaterial[] = Object.values(skin)
  type Lit = { material: MeshStandardMaterial; base: Color; glow?: number; from: number; to: number; now: number }
  const lit = new Map<string, Lit>()
  /** Matière d'une pièce qu'on peut mettre en avant. */
  const part = (id: string, color: string, metalness: number, roughness: number) => {
    const known = lit.get(id)
    if (known) return known.material
    const material = std(color, metalness, roughness)
    lit.set(id, { material, base: new Color(color), from: 0, to: 0, now: 0 })
    return material
  }
  const steel = std('#8d959c', 0.9, 0.38)
  const dark = std('#3b4147', 0.7, 0.5)
  const rubber = std('#17191a', 0, 0.86)

  /* ---------- carrosserie ---------- */
  const gltf = await new GLTFLoader().parseAsync(model, '')
  const found: Record<string, Mesh> = {}
  gltf.scene.updateMatrixWorld(true)
  gltf.scene.traverse((o) => {
    if (o instanceof Mesh) found[o.name] = o
  })
  /** Le modèle est compressé : son échelle est portée par le nœud. */
  const take = (name: string, material: Material) => {
    const src = found[name]!
    const m = new Mesh(src.geometry, material)
    src.matrixWorld.decompose(m.position, m.quaternion, m.scale)
    return m
  }
  const body = new Group()
  const car = new Group()
  const generic = new Group()
  body.add(generic)
  /** Trains, transmission et réservoir : gardés dans une vraie voiture, qui ne les a pas. */
  const under = [new Group(), new Group()] as const
  const drive = new Group()
  const store = new Group()
  const cageGroup = new Group()
  car.add(body, ...under, drive, store, cageGroup)
  scene.add(car)
  const depthOnly = new MeshBasicMaterial({ colorWrite: false, transparent: true })
  const veil = new Group()
  let veils = [veil]
  for (const [name, material] of Object.entries(skin)) {
    material.side = name === 'under' ? DoubleSide : FrontSide
    const m = take(name, material)
    m.renderOrder = 3
    const pre = take(name, depthOnly)
    pre.renderOrder = 2
    generic.add(m)
    veil.add(pre)
  }
  generic.add(veil)
  const addBody = (g: BufferGeometry, material: Material, place?: (m: Mesh) => void) => {
    const m = new Mesh(g, material)
    m.renderOrder = 3
    place?.(m)
    generic.add(m)
    return m
  }

  /* ---------- aéro ---------- */
  const carbon = (id: string) => {
    const known = lit.has(id)
    const m = part(id, '#212427', 0.45, 0.36)
    if (!known) {
      shell(m, ghost, flat)
      veiled.push(m)
    }
    return m
  }
  const nose: [number, number][] = [[0, 2.5], [0.5, 2.48], [0.72, 2.41], [0.9, 2.29], [1.03, 2.13], [1.1, 1.96], [1.1, 1.93], [0.6, 1.93]]
  const outline = [...nose, ...nose.slice(1).reverse().map(([x, z]): [number, number] => [-x, z])]
  const splitter = new Group()
  const blade = new Mesh(ribbon(outline, 0.012), carbon('splitter'))
  blade.rotation.x = Math.PI / 2
  blade.position.y = 0.125
  splitter.add(blade)
  for (const s of [1, -1]) {
    const fence = new Mesh(new BoxGeometry(0.01, 0.1, 0.2), carbon('splitter'))
    fence.position.set(s * 1.085, 0.17, 2.03)
    splitter.add(fence)
    splitter.add(rod(new Vector3(s * 0.34, 0.12, 2.46), new Vector3(s * 0.34, 0.3, 2.37), 0.006, steel))
  }
  generic.add(splitter)
  for (const s of [1, -1]) {
    // Bas de caisse et ailettes du diffuseur.
    addBody(new RoundedBoxGeometry(0.09, 0.022, 1.95, 2, 0.008), carbon('skirt'), (m) => m.position.set(s * 1.1, 0.13, 0.08))
    for (const x of [0.2, 0.46]) addBody(ribbon([[0, 0], [0.42, 0], [0.42, 0.16], [0.3, 0.13]], 0.008, 0.001), carbon('skirt'), (m) => {
      m.rotation.y = Math.PI / 2
      m.position.set(s * x, 0.11, -1.6)
    })
  }
  const wing = new Group()
  wing.position.set(0, 1.32, -1.66)
  const plane = new Mesh(new ExtrudeGeometry(new Shape(airfoil(0.36, 0.11, 0.06).map(([x, y]) => new Vector2(x, y))), { depth: 1.86, bevelEnabled: false }), carbon('wing'))
  plane.rotation.y = Math.PI / 2
  plane.position.x = -0.93
  const gurney = new Mesh(new BoxGeometry(1.86, 0.018, 0.004), carbon('wing'))
  gurney.position.set(0, 0.008, -0.36)
  wing.add(plane, gurney)
  generic.add(wing)
  for (const s of [1, -1]) {
    addBody(ribbon([[-0.04, 0.09], [0.4, 0.13], [0.42, 0.1], [0.42, -0.1], [0.36, -0.15], [0.06, -0.13], [-0.05, -0.05]], 0.007, 0.002), carbon('wing'), (m) => {
      m.rotation.y = Math.PI / 2
      m.position.set(s * 0.938 - 0.0035, 1.32, -1.66)
    })
    // Col de cygne : il tient l'aileron par-dessus.
    addBody(ribbon([[0, 0], [0.13, 0], [0.18, 0.2], [0.225, 0.33], [0.3, 0.37], [0.42, 0.355], [0.42, 0.325], [0.38, 0.32], [0.3, 0.435], [0.2, 0.4], [0.12, 0.28]].slice(0, 6).concat([[0.42, 0.395], [0.29, 0.415], [0.19, 0.385], [0.12, 0.26], [0.06, 0.1]]) as [number, number][], 0.012, 0.002), carbon('mount'), (m) => {
      m.rotation.y = Math.PI / 2
      m.position.set(s * 0.44 - 0.006, 0.985, -1.44)
    })
  }

  /* ---------- roues ---------- */
  const profile = (from: number, to: number, r0: number, r1: number) => {
    const g = new LatheGeometry([new Vector2(r0, from), new Vector2(mix(r0, r1, 0.5), mix(from, to, 0.5)), new Vector2(r1, to)], 56)
    g.rotateZ(-Math.PI / 2)
    return g
  }
  const flank = (s: number) => {
    const pts = [[0.268, 0.128], [0.285, 0.143], [0.325, 0.152], [0.362, 0.147], [0.379, 0.128]].map(([r, x]) => new Vector2(r, x! * s))
    const g = new LatheGeometry(s > 0 ? pts.reverse() : pts, 56)
    g.rotateZ(-Math.PI / 2)
    return g
  }
  const treads = [profile(-0.128, -0.0435, 0.379, 0.385), profile(-0.0425, 0.0425, 0.385, 0.385), profile(0.0435, 0.128, 0.385, 0.379)]
  const seams = [-0.043, 0.043].map((x) => {
    const g = new CylinderGeometry(0.3835, 0.3835, 0.002, 56)
    g.rotateZ(Math.PI / 2)
    g.translate(x, 0, 0)
    return g
  })
  const flanks = [flank(1), flank(-1)]
  const bands: MeshStandardMaterial[][] = []
  const wheels: { hold: Group; spin: Group; stock: Object3D[]; side: number; front: boolean }[] = []
  const treadMeshes: Mesh[] = []
  for (const [front, side] of [[true, 1], [true, -1], [false, 1], [false, -1]] as const) {
    const a = front ? 'F' : 'R'
    const hold = new Group()
    hold.rotation.order = 'YXZ'
    hold.position.set(side * TRACK, HUB, front ? FRONT : REAR)
    const spin = new Group()
    if (side < 0) spin.rotation.y = Math.PI
    hold.add(spin)
    spin.add(take('rim', part('rim' + a, '#5b6269', 0.85, 0.34)), take('disc', part('disc' + a, '#83898e', 0.85, 0.42)), take('caliper', part('disc' + a + 'c', '#4b5157', 0.6, 0.45)))
    for (const f of flanks) {
      const m = new Mesh(f, rubber)
      m.material.side = DoubleSide
      spin.add(m)
    }
    // Dans le repère de la roue, +x est toujours l'extérieur : intérieur, milieu, extérieur.
    const three = treads.map(() => std('#1b1d1f', 0, 0.82, { side: DoubleSide }))
    const stock = [...spin.children]
    treads.forEach((g, i) => {
      const m = new Mesh(g, three[i])
      treadMeshes.push(m)
      spin.add(m)
    })
    seams.forEach((g) => {
      const m = new Mesh(g, rubber)
      treadMeshes.push(m)
      spin.add(m)
    })
    bands.push(three)
    car.add(hold)
    wheels.push({ hold, spin, stock, side, front })
  }

  /* ---------- trains roulants ---------- */
  const V = (x: number, y: number, z: number) => new Vector3(x, y, z)
  const spring = coil(7, 0.056, 0.0085)
  const springs: { mesh: Mesh; front: boolean }[] = []
  const bars: { bar: Mesh; front: boolean }[] = []
  for (const front of [true, false]) {
    const a = front ? 'F' : 'R'
    const z = front ? FRONT : REAR
    const out = front ? 1 : -1
    for (const s of [1, -1]) {
      const g = new Group()
      for (const dz of [0.2, -0.2]) {
        g.add(rod(V(s * 0.34, 0.22, z + dz), V(s * 0.8, 0.235, z), 0.014, dark))
        g.add(rod(V(s * 0.42, 0.52, z + dz * 0.8), V(s * 0.77, 0.55, z), 0.012, dark))
        for (const [x, y, k] of [[0.34, 0.22, 1], [0.42, 0.52, 0.8]] as const) {
          const joint = new Mesh(new SphereGeometry(0.021, 16, 12), steel)
          joint.position.set(s * x, y, z + dz * k)
          g.add(joint)
        }
      }
      g.add(rod(V(s * 0.8, 0.2, z), V(s * 0.775, 0.58, z), 0.03, dark, 0.02))
      const low = V(s * 0.64, 0.255, z)
      const high = V(s * 0.45, 0.765, z)
      const strut = new Group()
      strut.position.copy(low)
      strut.quaternion.setFromUnitVectors(V(0, 1, 0), high.clone().sub(low).normalize())
      const cyl = (r: number, h: number, y: number, m: Material, top = r) => {
        const c = new Mesh(new CylinderGeometry(top, r, h, 24), m)
        c.position.y = y
        strut.add(c)
        return c
      }
      const damp = part('damper' + a, '#737b82', 0.85, 0.32)
      cyl(0.033, 0.25, 0.145, damp)
      cyl(0.036, 0.02, 0.265, damp)
      cyl(0.012, 0.28, 0.4, part('damper' + a, '', 0, 0))
      const bottle = cyl(0.021, 0.16, 0.12, damp)
      bottle.position.x = -s * 0.085
      const pipe = cyl(0.008, 0.07, 0.06, damp)
      pipe.rotation.z = Math.PI / 2
      pipe.position.x = -s * 0.05
      cyl(0.026, 0.06, 0.455, part('stop' + a, '#a59a72', 0, 0.7), 0.017)
      cyl(0.068, 0.012, 0.13, steel)
      cyl(0.064, 0.016, 0.5, steel)
      cyl(0.02, 0.05, 0.005, steel).rotation.x = Math.PI / 2
      cyl(0.02, 0.05, 0.54, steel).rotation.x = Math.PI / 2
      const c = new Mesh(spring, part('spring' + a, '#8a9299', 0.75, 0.4))
      c.position.y = 0.138
      c.scale.y = 0.354
      strut.add(c)
      springs.push({ mesh: c, front })
      g.add(strut)
      g.add(rod(V(s * 0.53, 0.33, z + out * 0.09), V(s * 0.56, 0.235, z + out * 0.05), 0.009, part('arb' + a, '#7d858c', 0.85, 0.36)))
      under[front ? 0 : 1].add(g)
    }
    const bz = z + out * 0.34
    const bar = new Mesh(tube([[0.53, 0.335, z + out * 0.09], [0.5, 0.335, bz - out * 0.03], [0.44, 0.335, bz], [0, 0.335, bz], [-0.44, 0.335, bz], [-0.5, 0.335, bz - out * 0.03], [-0.53, 0.335, z + out * 0.09]], 0.014, 90), part('arb' + a, '', 0, 0))
    under[front ? 0 : 1].add(bar)
    bars.push({ bar, front })
    for (const s of [1, -1]) {
      const clamp = new Mesh(new RoundedBoxGeometry(0.03, 0.05, 0.05, 2, 0.008), dark)
      clamp.position.set(s * 0.3, 0.335, bz)
      under[front ? 0 : 1].add(clamp)
    }
  }

  /* ---------- transmission et réservoir ---------- */
  const cast = part('diff', '#7b8389', 0.7, 0.46)
  const lathe = (pts: [number, number][], m: Material) => {
    const o = new Mesh(new LatheGeometry(pts.map(([r, y]) => new Vector2(r, y)), 40), m)
    o.rotation.z = Math.PI / 2
    return o
  }
  const diff = lathe([[0.001, -0.2], [0.055, -0.2], [0.058, -0.15], [0.1, -0.13], [0.135, -0.07], [0.142, -0.02], [0.165, -0.018], [0.165, 0.018], [0.142, 0.02], [0.135, 0.07], [0.1, 0.13], [0.058, 0.15], [0.055, 0.2], [0.001, 0.2]], cast)
  diff.position.set(0, HUB, REAR)
  drive.add(diff)
  for (let i = 0; i < 12; i += 1) {
    const b = new Mesh(new CylinderGeometry(0.009, 0.009, 0.05, 8), cast)
    const t = (i / 12) * Math.PI * 2
    b.rotation.z = Math.PI / 2
    b.position.set(0, HUB + Math.cos(t) * 0.153, REAR + Math.sin(t) * 0.153)
    drive.add(b)
  }
  for (const s of [1, -1]) {
    drive.add(rod(V(s * 0.2, HUB, REAR), V(s * 0.84, HUB, REAR), 0.019, steel))
    for (const [x, w] of [[0.25, 1], [0.74, -1]] as const) {
      const boot = lathe([[0.062, -0.05], [0.05, -0.035], [0.055, -0.02], [0.042, -0.005], [0.046, 0.01], [0.032, 0.025], [0.034, 0.035], [0.02, 0.05]].map(([r, y]) => [r!, y! * s * w * -1] as [number, number]), rubber)
      boot.position.set(s * x, HUB, REAR)
      drive.add(boot)
    }
  }
  const gears = part('gearbox', '#6b7379', 0.7, 0.5)
  const trunk = new Mesh(new CylinderGeometry(0.17, 0.105, 0.5, 8), gears)
  trunk.rotation.x = Math.PI / 2
  trunk.position.set(0, HUB, -0.9)
  drive.add(trunk)
  for (const [zz, r] of [[-0.65, 0.19], [-0.78, 0.168], [-0.9, 0.153], [-1.02, 0.138], [-1.14, 0.125]] as const) {
    const rib = new Mesh(new CylinderGeometry(r, r, 0.016, 8), gears)
    rib.rotation.x = Math.PI / 2
    rib.position.set(0, HUB, zz)
    drive.add(rib)
  }
  const cell = new MeshStandardMaterial({ color: '#8a929a', metalness: 0.1, roughness: 0.5, transparent: true, opacity: 0.2, depthWrite: false })
  const tankAt = { x: 0, y: 0.36, z: -0.33 }
  const tank = new Mesh(new RoundedBoxGeometry(0.92, 0.4, 0.34, 4, 0.05), cell)
  tank.position.set(tankAt.x, tankAt.y, tankAt.z)
  tank.renderOrder = 1
  const fuel = new Mesh(new RoundedBoxGeometry(0.89, 0.37, 0.31, 4, 0.04), part('tank', '#59626a', 0.1, 0.45))
  store.add(tank, fuel)
  const cap = new Mesh(new CylinderGeometry(0.05, 0.05, 0.03, 24), steel)
  cap.position.set(0.26, tankAt.y + 0.215, tankAt.z)
  store.add(cap)

  /* ---------- arceau ---------- */
  const cage = std('#535a61', 0.6, 0.5)
  cageGroup.add(new Mesh(tube([[0.7, 0.15, -0.56], [0.72, 0.6, -0.56], [0.66, 0.95, -0.53], [0.52, 1.07, -0.5], [0, 1.09, -0.5], [-0.52, 1.07, -0.5], [-0.66, 0.95, -0.53], [-0.72, 0.6, -0.56], [-0.7, 0.15, -0.56]], 0.019, 80), cage))
  for (const s of [1, -1]) {
    cageGroup.add(new Mesh(tube([[s * 0.56, 1.06, -0.5], [s * 0.6, 1.07, 0.1], [s * 0.66, 0.98, 0.62], [s * 0.76, 0.8, 1.02], [s * 0.78, 0.15, 1.08]], 0.017, 50), cage))
    cageGroup.add(rod(V(s * 0.6, 1.02, -0.52), V(s * 0.46, 0.62, -1.62), 0.017, cage))
    cageGroup.add(rod(V(s * 0.71, 0.3, -0.55), V(-s * 0.55, 1.03, -0.51), 0.014, cage))
  }
  cageGroup.add(rod(V(0.64, 1.0, 0.5), V(-0.64, 1.0, 0.5), 0.015, cage))

  /* ---------- sol et repères ---------- */
  const blur = document.createElement('canvas')
  blur.width = 128
  blur.height = 256
  const ink = blur.getContext('2d')!
  ink.filter = 'blur(13px)'
  ink.fillStyle = '#000'
  ink.beginPath()
  ink.roundRect(30, 34, 68, 188, 20)
  ink.fill()
  const shade = new Mesh(new PlaneGeometry(4.1, 6), new MeshBasicMaterial({ map: new CanvasTexture(blur), transparent: true, opacity: 0.75, depthWrite: false }))
  shade.rotation.x = -Math.PI / 2
  shade.position.set(0, 0.001, 0.22)
  scene.add(shade)

  const guides: { object: Object3D; on: (place: Place, axle: Axle) => boolean }[] = []
  const dash = new LineDashedMaterial({ color: '#c3c9cf', dashSize: 0.035, gapSize: 0.025, transparent: true, opacity: 0.8, depthTest: false })
  const blue = new LineBasicMaterial({ color: ACCENT, depthTest: false, transparent: true })
  const line = (a: Vector3, b: Vector3, m: Material) => {
    const l = new Line(new BufferGeometry().setFromPoints([a, b]), m)
    l.computeLineDistances()
    l.renderOrder = 9
    return l
  }
  const rails = [new Group(), new Group()] as const
  const levels: [Object3D, 0 | 1][] = []
  scene.add(...rails)
  for (const { hold, side, front } of wheels) {
    const x = side * TRACK
    const z = front ? FRONT : REAR
    const face = front ? 0.42 : -0.42
    const plumb = line(V(x, 0, z + face), V(x, 1, z + face), dash)
    const lean = line(V(0, -HUB, face), V(0, 1 - HUB, face), blue)
    const ahead = line(V(x, 0.8, z - 0.62), V(x, 0.8, z + 0.62), dash)
    const aim = line(V(0, 0.42, -0.62), V(0, 0.42, 0.62), blue)
    rails[front ? 0 : 1].add(plumb, ahead)
    hold.add(lean, aim)
    levels.push([lean, front ? 0 : 1], [aim, front ? 0 : 1])
    const mine = (axle: Axle) => (axle === 'front') === front
    guides.push({ object: plumb, on: (p, a) => p === 'camber' && mine(a) }, { object: lean, on: (p, a) => p === 'camber' && mine(a) })
    guides.push({ object: ahead, on: (p, a) => p === 'toe' && mine(a) }, { object: aim, on: (p, a) => p === 'toe' && mine(a) })
  }
  const floor = line(V(1.3, 0.002, -3), V(1.3, 0.002, 3.2), dash)
  scene.add(floor)
  guides.push({ object: floor, on: (p) => p === 'ride_height' })
  // L'espace sous le châssis, en bleu.
  const gaps = [true, false].map((front) => {
    const m = new Mesh(new PlaneGeometry(1, 1), new MeshBasicMaterial({ color: ACCENT, transparent: true, opacity: 0.55, side: DoubleSide, depthTest: false }))
    m.rotation.y = Math.PI / 2
    m.renderOrder = 8
    scene.add(m)
    guides.push({ object: m, on: (p, a) => p === 'ride_height' && (a === 'front') === front })
    return { mesh: m, z: front ? FRONT - 0.63 : REAR + 0.635, front }
  })

  /* ---------- état et mouvement ---------- */
  const REST: Pose = { camber: [-3, -2.5], toe: [0, 0], height: [0.5, 0.5], spring: [0.5, 0.5], bar: [0.5, 0.5], wing: [0.5, 0.5], bias: 0.6, fuel: 0.4 }
  let poseFrom = REST
  let poseTo = REST
  let poseNow = REST
  let poseAt = 0
  let place: Place = 'car'
  let axle: Axle = 'front'
  const view = (s: Shot, p: Place, a: Axle) => {
    const i = a === 'front' ? 0 : 1
    const long = (at.nose - at.tail) / (GENERIC.nose - GENERIC.tail)
    const whole = ['top', 'car', 'suspension', 'brakes'].includes(p)
    const [y, z] = p === 'wing' && i === 1 ? [at.wing[0] - 0.18, at.wing[1] + 0.05] : [s.at[1], whole ? (at.nose + at.tail) / 2 : along(s.at[2])]
    const far = s.far * (whole ? long : Math.max(0.95, at.side / GENERIC.side))
    return { x: s.at[0] * (at.x[i] / TRACK), y, z, yaw: s.yaw, tilt: s.tilt, far, ghost: s.xray ? 1 : 0, heat: s.warm ? 1 : 0 }
  }
  let viewTo = view(shot('car', 'front'), 'car', 'front')
  let viewFrom = viewTo
  let viewNow = viewTo
  let viewAt = 0
  let real: { car: RealCar; drop: () => void } | null = null
  let warm: [number, number, number][] | null = null
  const turn = { yaw: 0, tilt: 0 }
  let frame = 0
  let width = 0
  let height = 0
  const still = matchMedia('(prefers-reduced-motion: reduce)')
  const lerpPose = (a: Pose, b: Pose, t: number): Pose => {
    const two = (k: 'camber' | 'toe' | 'height' | 'spring' | 'bar' | 'wing'): [number, number] => [mix(a[k][0], b[k][0], t), mix(a[k][1], b[k][1], t)]
    return { camber: two('camber'), toe: two('toe'), height: two('height'), spring: two('spring'), bar: two('bar'), wing: two('wing'), bias: mix(a.bias, b.bias, t), fuel: mix(a.fuel, b.fuel, t) }
  }

  let flaps: [Group, 0 | 1][] = []
  function applyPose() {
    const p = poseNow
    for (const { hold, side, front } of wheels) {
      const i = front ? 0 : 1
      hold.rotation.set(0, rad(-p.toe[i] * side), rad(-p.camber[i] * side))
    }
    const lift = (h: number) => (h - 0.5) * 0.07
    const [f, r] = [lift(p.height[0]), lift(p.height[1])]
    const slope = (f - r) / (at.z[0] - at.z[1])
    body.rotation.x = -Math.atan(slope)
    body.position.y = r - slope * at.z[1]
    for (const g of gaps) {
      const z = along(g.z)
      const gap = Math.max(0.01, at.floor + body.position.y + slope * z)
      g.mesh.scale.set(0.5, gap, 1)
      g.mesh.position.set(at.side + 0.01, gap / 2, z)
    }
    for (const s of springs) {
      const k = 0.8 + p.spring[s.front ? 0 : 1] * 0.5
      s.mesh.scale.set(k, 0.354, k)
    }
    for (const b of bars) b.bar.scale.y = b.bar.scale.z = 1
    const flap = rad(mix(-1, 17, p.wing[1]))
    wing.rotation.x = flap
    // L'aileron du jeu garde son angle d'origine au milieu du réglage.
    for (const [pivot, i] of flaps) pivot.rotation.x = i === 1 ? flap - rad(8) : rad(mix(-7, 7, p.wing[0]))
    splitter.position.z = mix(-0.05, 0.06, p.wing[0])
    const full = Math.max(0.04, Math.min(1, p.fuel))
    fuel.scale.y = full
    fuel.position.set(tankAt.x, tankAt.y - 0.185 * (1 - full), tankAt.z)
  }

  function draw(now: number) {
    frame = 0
    const t = Math.min(1, (now - viewAt) / MOVE_MS)
    const k = ease(t)
    const key = Object.keys(viewTo) as (keyof typeof viewTo)[]
    viewNow = Object.fromEntries(key.map((n) => [n, mix(viewFrom[n], viewTo[n], k)])) as typeof viewTo
    const q = Math.min(1, (now - poseAt) / 260)
    poseNow = lerpPose(poseFrom, poseTo, 1 - (1 - q) ** 3)
    applyPose()

    ghost.value = viewNow.ghost
    flat.value = viewNow.heat
    for (const three of bands) for (const m of three) m.emissiveIntensity = warm ? viewNow.heat * 0.95 : 0
    // Les pneus du jeu restent visibles hors de la vue des températures.
    for (const m of treadMeshes) m.visible = !real || (warm !== null && viewNow.heat > 0.35)
    const clear = viewNow.ghost > 0.001
    for (const v of veils) v.visible = clear
    for (const m of veiled)
      if (m.transparent !== (clear || m.userData.clear === true)) {
        m.transparent = clear || m.userData.clear === true
        m.needsUpdate = true
      }
    for (const [id, l] of lit) {
      l.now = mix(l.from, l.to, k)
      const share = id.startsWith('discF') ? 0.35 + poseNow.bias * 0.9 : id.startsWith('discR') ? 0.35 + (1 - poseNow.bias) * 0.9 : 1
      l.material.color.copy(l.base).lerp(ACCENT, Math.min(1, l.now * 0.72 * share))
      l.material.emissive.copy(ACCENT)
      l.material.emissiveIntensity = l.now * (l.glow ?? 0.22) * share
    }
    store.visible = !real || place === 'fuel'
    for (const g of guides) g.object.visible = t > 0.55 && g.on(place, axle)

    // Un cadre étroit recule la caméra pour garder la pièce entière.
    const aspect = width / Math.max(1, height)
    const far = viewNow.far * Math.max(1, (place === 'top' ? 1.05 : 1.75) / aspect)
    const yaw = rad(viewNow.yaw + turn.yaw)
    const tilt = rad(Math.min(88, Math.max(0.05, viewNow.tilt + turn.tilt)))
    camera.position.set(viewNow.x + far * Math.sin(tilt) * Math.sin(yaw), viewNow.y + far * Math.cos(tilt), viewNow.z + far * Math.sin(tilt) * Math.cos(yaw))
    camera.lookAt(viewNow.x, viewNow.y, viewNow.z)
    renderer.render(scene, camera)
    onDraw?.(wheels.map(({ side, front }) => {
      const i = front ? 0 : 1
      const p = V(side * (at.x[i] + at.w[i] / 2), at.y[i], at.z[i]).project(camera)
      return [((p.x + 1) / 2) * width, ((1 - p.y) / 2) * height]
    }))
    if (t < 1 || q < 1) wake()
  }
  // Rien ne tourne quand rien ne bouge : le jeu garde toute la carte graphique.
  const wake = () => {
    frame ||= requestAnimationFrame(draw)
  }

  const resize = new ResizeObserver(([entry]) => {
    const { width: w, height: h } = entry!.contentRect
    if (!w || !h) return
    ;[width, height] = [w, h]
    renderer.setSize(w, h, false)
    camera.aspect = w / h
    camera.updateProjectionMatrix()
    // Redessine tout de suite, sinon la toile clignote.
    cancelAnimationFrame(frame)
    draw(performance.now())
  })

  let grab: { x: number; y: number; yaw: number; tilt: number } | null = null
  const down = (e: PointerEvent) => {
    grab = { x: e.clientX, y: e.clientY, ...turn }
    canvas.setPointerCapture(e.pointerId)
  }
  const drag = (e: PointerEvent) => {
    if (!grab) return
    turn.yaw = grab.yaw - (e.clientX - grab.x) * 0.35
    turn.tilt = Math.min(88 - viewTo.tilt, Math.max(-viewTo.tilt, grab.tilt - (e.clientY - grab.y) * 0.25))
    wake()
  }
  const up = () => {
    grab = null
  }
  canvas.addEventListener('pointerdown', down)
  canvas.addEventListener('pointermove', drag)
  canvas.addEventListener('pointerup', up)
  canvas.addEventListener('pointercancel', up)

  function travel(to: typeof viewTo, animate: boolean) {
    // Repart de ce qui est à l'écran, par le chemin le plus court.
    const yaw = viewNow.yaw + turn.yaw
    const near = to.yaw + 360 * Math.round((yaw - to.yaw) / 360)
    viewFrom = { ...viewNow, yaw, tilt: Math.max(0.05, viewNow.tilt + turn.tilt) }
    viewTo = { ...to, yaw: near }
    turn.yaw = turn.tilt = 0
    viewAt = animate && !still.matches ? performance.now() : -1e6
    wake()
  }

  /** Replace trains, roues, repères et ombre sous la voiture affichée. */
  function settle() {
    wheels.forEach(({ hold, spin, stock, side, front }) => {
      const i = front ? 0 : 1
      hold.position.set(side * at.x[i], at.y[i], at.z[i])
      const k = (at.r[i] / HUB) * (real ? 1.012 : 1)
      spin.scale.set(at.w[i] / (HALF_TYRE * 2), k, k)
      for (const m of stock) m.visible = !real
    })
    ;[...under, ...rails].forEach((g, n) => {
      const i = (n % 2) as 0 | 1
      const z = i === 0 ? FRONT : REAR
      g.scale.set(at.x[i] / TRACK, at.y[i] / HUB, 1)
      g.position.z = at.z[i] - z
    })
    for (const [l, i] of levels) l.scale.setScalar(at.y[i] / HUB)
    drive.scale.copy(under[1].scale)
    drive.position.copy(under[1].position)
    const slim = real?.car.arms === true
    store.scale.set(slim ? 0.55 : at.x[1] / TRACK, slim ? 0.8 : 1, slim ? 0.7 : 1)
    store.position.z = along(tankAt.z) - tankAt.z * store.scale.z
    for (const g of under) g.visible = !slim
    drive.visible = !real?.car.gearbox
    generic.visible = cageGroup.visible = !real
    shade.scale.set(at.side / GENERIC.side, (at.nose - at.tail) / (GENERIC.nose - GENERIC.tail), 1)
    shade.position.z = (at.nose + at.tail) / 2
    floor.position.x = at.side - 1.1
  }

  function show(next: RealCar | null) {
    real?.drop()
    real = null
    veiled = veiled.filter((m) => !m.userData.real)
    veils = [veil]
    flaps = []
    for (const id of [...lit.keys()]) if (id.includes('*')) lit.delete(id)
    at = GENERIC
    if (next) {
      const c = next
      at = {
        z: [(c.hubs[0]!.z + c.hubs[1]!.z) / 2, (c.hubs[2]!.z + c.hubs[3]!.z) / 2],
        x: [(c.hubs[0]!.x - c.hubs[1]!.x) / 2, (c.hubs[2]!.x - c.hubs[3]!.x) / 2],
        y: [(c.hubs[0]!.y + c.hubs[1]!.y) / 2, (c.hubs[2]!.y + c.hubs[3]!.y) / 2],
        r: c.radius, w: c.width, nose: c.max.z, tail: c.min.z, side: Math.max(c.max.x, -c.min.x) * 0.95, floor: c.floor,
        wing: c.wing ? [c.wing.y, c.wing.z] : [c.max.y * 0.85, c.min.z + 0.25],
      }
      const shellGroup = new Group()
      const lid = new Group()
      shellGroup.add(lid)
      body.add(shellGroup)
      const made: Material[] = []
      const extra: Object3D[] = []
      const cache = new Map<string, MeshStandardMaterial>()
      c.pieces.forEach((piece, n) => {
        const { look, geometry, corner, role } = piece
        const key = `${look.name}/${corner === null}/${role ?? ''}`
        let m = cache.get(key)
        if (!m) {
          m = std('#ffffff', look.glass ? 0.2 : look.metalness, look.glass ? 0.06 : look.roughness, {
            map: look.map, side: DoubleSide, transparent: look.glass, opacity: look.glass ? 0.45 : 1, alphaTest: look.cutout ? 0.4 : 0,
          })
          m.color.copy(look.glass ? new Color('#0b0e10') : look.color)
          m.userData = { real: true, clear: look.glass }
          look.map?.addEventListener('ready' as never, wake as never)
          cache.set(key, m)
          made.push(m)
          // Suspension et boîte restent pleines quand la caisse devient transparente.
          const inner = role === 'armF' || role === 'armR' || role === 'gearbox'
          if (look.detail) paint(m, look.detail, look.repeat)
          look.detail?.addEventListener('ready' as never, wake as never)
          if (corner === null && !inner) {
            shell(m, ghost, flat, !look.glass)
            veiled.push(m)
          }
          if (role) lit.set(`${role}*${n}`, { material: m, base: m.color.clone(), glow: 0.5, from: 0, to: 0, now: 0 })
        }
        const mesh = new Mesh(geometry, m)
        if (corner !== null) {
          wheels[corner]!.hold.add(mesh)
          extra.push(mesh)
          return
        }
        if (role === 'armF' || role === 'armR' || role === 'gearbox') {
          body.add(mesh)
          extra.push(mesh)
          return
        }
        mesh.renderOrder = look.glass ? 4 : 3
        const pre = new Mesh(geometry, depthOnly)
        pre.renderOrder = 2
        const axis = piece.flap && (role === 'wing' || role === 'splitter') ? c.flaps[role] : null
        if (axis) {
          for (const [inner, parent] of [[mesh, shellGroup], [pre, lid]] as const) {
            const pivot = new Group()
            pivot.position.copy(axis)
            inner.position.copy(axis).negate()
            parent.add(pivot)
            pivot.add(inner)
            flaps.push([pivot, role === 'wing' ? 1 : 0])
          }
          return
        }
        shellGroup.add(mesh)
        if (!look.glass) lid.add(pre)
      })
      veils = [lid]
      real = {
        car: c,
        drop() {
          body.remove(shellGroup)
          for (const o of extra) o.removeFromParent()
          for (const p of c.pieces) {
            p.geometry.dispose()
            p.look.map?.dispose()
            p.look.detail?.dispose()
          }
          for (const m of made) m.dispose()
        },
      }
    }
    settle()
    applyPose()
  }

  settle()
  applyPose()
  resize.observe(canvas.parentElement ?? canvas)

  /** Une pièce du jeu répond aux réglages de la pièce générique qu'elle remplace. */
  const answers = (id: string, chosen: string[]) => {
    const name = id.split('*')[0]!
    if (chosen.includes(name) || (id.endsWith('c') && chosen.includes(id.slice(0, -1)))) return true
    if (name === 'armF' || name === 'armR') return ['spring', 'damper', 'stop', 'arb'].some((k) => chosen.includes(k + name.at(-1)))
    return name === 'gearbox' && id.includes('*') && chosen.includes('diff')
  }

  function aim(animate: boolean) {
    const s = shot(place, axle)
    for (const [id, l] of lit) {
      l.from = l.now
      l.to = answers(id, s.lit ?? []) ? 1 : 0
    }
    travel(view(s, place, axle), animate)
  }

  return {
    focus(next, which = null, animate = true) {
      place = next
      axle = which ?? (next === 'wing' ? 'rear' : 'front')
      aim(animate)
    },
    pose(next, animate = true) {
      poseFrom = poseNow
      poseTo = { ...poseTo, ...next }
      poseAt = animate && !still.matches ? performance.now() : -1e6
      wake()
    },
    tyres(temps) {
      warm = temps
      bands.forEach((three, w) => three.forEach((m, i) => temps && m.emissive.copy(heat(temps[w]![i]!))))
      wake()
    },
    show(next) {
      show(next)
      aim(false)
    },
    recentre: () => travel(view(shot(place, axle), place, axle), true),
    dispose() {
      real?.drop()
      cancelAnimationFrame(frame)
      resize.disconnect()
      canvas.removeEventListener('pointerdown', down)
      canvas.removeEventListener('pointermove', drag)
      canvas.removeEventListener('pointerup', up)
      canvas.removeEventListener('pointercancel', up)
      scene.traverse((o) => {
        if (!(o instanceof Mesh || o instanceof Line)) return
        o.geometry.dispose()
        for (const m of [o.material].flat() as Material[]) m.dispose()
      })
      env.dispose()
      renderer.dispose()
      renderer.forceContextLoss()
    },
  }
}
