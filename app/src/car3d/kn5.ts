import {
  BufferAttribute, BufferGeometry, Color, CompressedTexture, DataTexture, LinearFilter, LinearMipmapLinearFilter, Matrix3, Matrix4,
  RepeatWrapping, RGBA_BPTC_Format, SRGBColorSpace, Texture, Vector3, type PixelFormat,
} from 'three'
import { DDSLoader } from 'three/addons/loaders/DDSLoader.js'

/** Lecture du modèle 3D d'une voiture d'Assetto Corsa, en mémoire, sans rien écrire. */

export const CORNERS = ['LF', 'RF', 'LR', 'RR'] as const
/** Une voiture : le reste (collision, stand, animations) n'a pas ces quatre roues. */
export class NotACar extends Error {}

export interface Look {
  name: string
  color: Color
  map: Texture | null
  /** Peinture ou motif multiplié à `map`, là où son alpha est transparent. */
  detail: Texture | null
  repeat: number
  roughness: number
  metalness: number
  glass: boolean
  cutout: boolean
}
export interface Piece {
  look: Look
  geometry: BufferGeometry
  /** Coin auquel la pièce est attachée, sinon la caisse. */
  corner: number | null
  role: Role | null
  /** Tourne avec la roue : pneu, jante ou disque. */
  wheel: boolean
  /** Volet qui pivote avec le réglage. */
  flap: boolean
}
export type Role = 'wing' | 'splitter' | 'discF' | 'discR' | 'armF' | 'armR' | 'gearbox'
export interface RealCar {
  pieces: Piece[]
  /** Centre de chaque roue, sol à y = 0. */
  hubs: Vector3[]
  radius: [front: number, rear: number]
  width: [front: number, rear: number]
  /** Caisse sans les roues. */
  min: Vector3
  max: Vector3
  floor: number
  wing: Vector3 | null
  flaps: { wing: Vector3 | null; splitter: Vector3 | null }
  /** Le modèle montre ses propres triangles de suspension, ou sa boîte. */
  arms: boolean
  gearbox: boolean
}

class Reader {
  at = 0
  private view: DataView
  constructor(private buffer: ArrayBuffer) {
    this.view = new DataView(buffer)
  }
  private step(n: number) {
    if (n < 0 || this.at + n > this.buffer.byteLength) throw new NotACar('Fichier incomplet ou protégé.')
    this.at += n
    return this.at - n
  }
  byte = () => this.view.getUint8(this.step(1))
  int = () => this.view.getInt32(this.step(4), true)
  float = () => this.view.getFloat32(this.step(4), true)
  floats = (n: number) => Array.from({ length: n }, this.float)
  bytes = (n: number) => new Uint8Array(this.buffer, this.step(n), n)
  text = () => new TextDecoder().decode(this.bytes(this.int()))
  /** Un nombre d'éléments qui tient dans ce qui reste à lire. */
  count(size: number) {
    const n = this.int()
    if (n < 0 || n * size > this.buffer.byteLength - this.at) throw new NotACar('Fichier incomplet ou protégé.')
    return n
  }
}

interface Raw {
  name: string
  shader: string
  blend: number
  cutout: boolean
  props: Map<string, number>
  maps: Map<string, string>
}
interface Baked {
  material: number
  corner: number | null
  path: string
  position: Float32Array
  normal: Float32Array
  uv: Float32Array
  index: Uint32Array
}

/** Pièces que le jeu ne montre pas sur une voiture arrêtée et intacte. */
const HIDDEN = /^(COCKPIT_LR|STEER_LR|DAMAGE_GLASS.*|CINTURE_ON|.*(^|_)BLUR(_.*|$).*)$/i

/** `skin` remplace les textures du même nom, comme dans le jeu. */
export function readKn5(buffer: ArrayBuffer, skin: Map<string, Uint8Array> = new Map()): RealCar {
  const r = new Reader(buffer)
  if (new TextDecoder().decode(r.bytes(6)) !== 'sc6969') throw new NotACar('Ce n’est pas un fichier .kn5.')
  if (r.int() > 5) r.int()

  const files = new Map<string, Uint8Array>()
  for (let n = r.count(4); n > 0; n -= 1) {
    if (r.int() === 0) continue
    const name = r.text()
    files.set(name.toLowerCase(), r.bytes(r.count(1)))
  }
  for (const [name, data] of skin) if (files.has(name)) files.set(name, data)
  const materials = Array.from({ length: r.count(18) }, (): Raw => {
    const [name, shader, blend, cutout] = [r.text(), r.text(), r.byte(), r.byte() !== 0]
    r.int()
    const props = new Map<string, number>()
    for (let n = r.count(44); n > 0; n -= 1) {
      props.set(r.text(), r.float())
      r.bytes(36)
    }
    const maps = new Map<string, string>()
    for (let n = r.count(12); n > 0; n -= 1) {
      const slot = r.text()
      r.int()
      maps.set(slot, r.text().toLowerCase())
    }
    return { name, shader, blend, cutout, props, maps }
  })

  const baked: Baked[] = []
  const wheel: (Vector3 | undefined)[] = []
  const node = (parent: Matrix4, corner: number | null, path: string, shown: boolean, depth: number) => {
    if (depth > 200) throw new NotACar('Fichier incomplet ou protégé.')
    const kind = r.int()
    const name = r.text()
    const children = r.count(13)
    const active = r.byte() !== 0
    let visible = shown && active && !HIDDEN.test(name)
    let world = parent
    if (kind === 1) {
      world = parent.clone().multiply(new Matrix4().fromArray(r.floats(16)))
      const at = CORNERS.findIndex((c) => new RegExp(`^(WHEEL|HUB|SUSP|DISC|RIM|TYRE)_${c}$`, 'i').test(name))
      if (at >= 0) {
        corner = at
        if (/^WHEEL/i.test(name)) wheel[at] = new Vector3().setFromMatrixPosition(world)
      }
      path += '/' + name
    } else if (kind === 2 || kind === 3) {
      r.byte()
      visible = r.byte() !== 0 && visible
      r.byte()
      if (kind === 3) for (let n = r.count(68); n > 0; n -= 1) {
        r.text()
        r.bytes(64)
      }
      const stride = kind === 3 ? 76 : 44
      const n = r.count(stride)
      const vertices = r.bytes(n * stride)
      const m = r.count(2)
      const faces = r.bytes(m * 2)
      const material = r.int()
      r.int()
      const near = r.float()
      r.float()
      if (kind === 2) {
        r.floats(4)
        visible = r.byte() !== 0 && visible
      }
      // Les ceintures et autres pièces animées restent de côté.
      if (visible && near <= 0 && kind === 2 && n > 0 && m >= 3 && materials[material]) {
        const v = new DataView(vertices.buffer, vertices.byteOffset, vertices.byteLength)
        const f = new DataView(faces.buffer, faces.byteOffset, faces.byteLength)
        const turn = new Matrix3().getNormalMatrix(world)
        const [position, normal, uv] = [new Float32Array(n * 3), new Float32Array(n * 3), new Float32Array(n * 2)]
        const p = new Vector3()
        for (let i = 0; i < n; i += 1) {
          const o = i * stride
          p.set(v.getFloat32(o, true), v.getFloat32(o + 4, true), v.getFloat32(o + 8, true)).applyMatrix4(world).toArray(position, i * 3)
          p.set(v.getFloat32(o + 12, true), v.getFloat32(o + 16, true), v.getFloat32(o + 20, true)).applyMatrix3(turn).normalize().toArray(normal, i * 3)
          uv[i * 2] = v.getFloat32(o + 24, true)
          uv[i * 2 + 1] = v.getFloat32(o + 28, true)
        }
        const index = new Uint32Array(m - (m % 3))
        for (let i = 0; i < index.length; i += 1) index[i] = Math.min(n - 1, f.getUint16(i * 2, true))
        baked.push({ material, corner, path: path + '/' + name, position, normal, uv, index })
      }
    } else throw new NotACar('Fichier incomplet ou protégé.')
    for (let i = 0; i < children; i += 1) node(world, corner, path, visible, depth + 1)
  }
  node(new Matrix4(), null, '', true, 0)
  if (![0, 1, 2, 3].every((i) => wheel[i])) throw new NotACar('Les quatre roues sont introuvables : choisis le fichier principal de la voiture.')
  return assemble(baked, wheel as Vector3[], materials, files)
}

function assemble(baked: Baked[], wheel: Vector3[], materials: Raw[], files: Map<string, Uint8Array>): RealCar {
  // Avant vers +z et gauche vers +x, quel que soit le sens du modèle.
  const sx = Math.sign(wheel[0]!.x - wheel[1]!.x) || 1
  const sz = Math.sign(wheel[0]!.z - wheel[2]!.z) || 1
  const range = (list: Baked[], axis: number) => {
    let [lo, hi] = [Infinity, -Infinity]
    for (const { position } of list)
      for (let i = axis; i < position.length; i += 3) {
        lo = Math.min(lo, position[i]!)
        hi = Math.max(hi, position[i]!)
      }
    return [lo, hi] as const
  }
  const tyres = CORNERS.map((c, i) => baked.filter((b) => b.corner === i && new RegExp(`/WHEEL_${c}/`, 'i').test(b.path)))
  if (tyres.some((t) => t.length === 0)) throw new NotACar('Les roues de ce modèle sont vides ou protégées.')
  const ground = Math.min(...tyres.map((t) => range(t, 1)[0]))
  for (const b of baked)
    for (let i = 0; i < b.position.length; i += 3) {
      b.position[i]! *= sx
      b.position[i + 1]! -= ground
      b.position[i + 2]! *= sz
      b.normal[i]! *= sx
      b.normal[i + 2]! *= sz
    }
  const hubs = wheel.map((w) => new Vector3(w.x * sx, w.y - ground, w.z * sz))
  const span = (list: Baked[], axis: number) => {
    const [lo, hi] = range(list, axis)
    return hi - lo
  }
  const pair = (f: (i: number) => number): [number, number] => [(f(0) + f(1)) / 2, (f(2) + f(3)) / 2]
  // Un nœud de roue porte parfois l'arbre de transmission : seul le pneu donne les mesures.
  const rubber = tyres.map((t) => {
    const tall = Math.max(...t.map((b) => span([b], 1)))
    return t.filter((b) => span([b], 1) > tall * 0.9)
  })
  const radius = pair((i) => span(rubber[i]!, 1) / 2)
  const width = pair((i) => span(rubber[i]!, 0))
  const shell = baked.filter((b) => b.corner === null)
  const [min, max] = [0, 1].map((k) => new Vector3(...([0, 1, 2].map((a) => range(shell, a)[k]) as [number, number, number]))) as [Vector3, Vector3]
  const size = max.clone().sub(min)
  if (!(size.z > 1.5 && size.z < 9 && size.x > 0.7 && size.x < 4 && radius[0] > 0.1 && radius[0] < 0.8)) throw new NotACar('Ce modèle est protégé par son auteur ou n’est pas une voiture.')

  // Le jeu n'impose pas ces noms : on ne reconnaît une pièce que si son nom et sa place concordent.
  const mid = (b: Baked, a: number) => (range([b], a)[0] + range([b], a)[1]) / 2
  const role = (b: Baked): Role | null => {
    const front = b.corner === null ? mid(b, 2) > (hubs[0]!.z + hubs[2]!.z) / 2 : b.corner < 2
    if (/dis[ck]|brake|caliper|pinza/i.test(b.path) && b.corner !== null) return front ? 'discF' : 'discR'
    if (/\/(SUSP|[UL]WB|PUSH_?ROD|TOE|STEER)_[LR][FR]?\b/i.test(b.path)) return front ? 'armF' : 'armR'
    if (b.corner !== null || /COCKPIT|STEER/i.test(b.path)) return null
    if (/gear_?box|cambio/i.test(b.path)) return 'gearbox'
    const across = span([b], 0) > size.x * 0.4
    if (/wing|spoiler|aileron|alettone|aerofoil/i.test(b.path) && across) {
      if (mid(b, 2) < hubs[2]!.z + 0.3 && mid(b, 1) > radius[1] * 1.6 && span([b], 2) < 1.2) return 'wing'
      if (mid(b, 2) > hubs[0]!.z && mid(b, 1) < radius[0] * 1.3) return 'splitter'
    }
    if (/splitter|front_?lip|lama/i.test(b.path) && across && mid(b, 2) > hubs[0]!.z && mid(b, 1) < radius[0] * 1.3) return 'splitter'
    return null
  }
  const moves = (b: Baked) => /[FR]_WING\b|FLAP/i.test(b.path)

  const looks = new Map<number, Look>()
  // Un arbre de transmission dépasse largement du pneu : il ne fait pas partie de la roue.
  const round = (b: Baked) => {
    if (b.corner === null || !/\/(WHEEL|DISC|RIM|TYRE)_[LR][FR]\//i.test(b.path)) return false
    const half = width[b.corner < 2 ? 0 : 1] * 0.75
    const [lo, hi] = range([b], 0)
    return lo > hubs[b.corner]!.x - half && hi < hubs[b.corner]!.x + half
  }
  const groups = new Map<string, { wheel: boolean; list: Baked[]; corner: number | null; role: Role | null; flap: boolean; material: number }>()
  const named: Partial<Record<Role, Baked[]>> = {}
  const flaps: Record<string, Baked[]> = { wing: [], splitter: [] }
  for (const b of baked) {
    const r = role(b)
    if (r) (named[r] ??= []).push(b)
    const flap = (r === 'wing' || r === 'splitter') && moves(b)
    if (flap) flaps[r]!.push(b)
    const wheel = round(b)
    const key = `${b.material}/${b.corner}/${r}/${flap}/${wheel}`
    const group = groups.get(key)
    if (group) group.list.push(b)
    else groups.set(key, { wheel, list: [b], corner: b.corner, role: r, flap, material: b.material })
  }
  const centre = (list?: Baked[]) =>
    list?.length ? new Vector3(0, (range(list, 1)[0] + range(list, 1)[1]) / 2, (range(list, 2)[0] + range(list, 2)[1]) / 2) : null
  const floor = Math.min(...shell.filter((b) => span([b], 0) > size.x * 0.4).map((b) => range([b], 1)[0]), radius[0])
  return {
    pieces: [...groups.values()].map((g) => {
      let look = looks.get(g.material)
      if (!look) looks.set(g.material, (look = lookOf(materials[g.material]!, files)))
      return { look, geometry: join(g.list, g.corner === null ? null : hubs[g.corner]!), corner: g.corner, role: g.role, wheel: g.wheel, flap: g.flap }
    }),
    hubs, radius, width, min, max,
    floor: Math.max(0.02, floor),
    wing: centre(named.wing),
    flaps: { wing: centre(flaps.wing), splitter: centre(flaps.splitter) },
    arms: baked.some((b) => /\/[UL]WB_/i.test(b.path)),
    gearbox: named.gearbox !== undefined,
  }
}

/** Une seule géométrie par matière, faces tournées du côté de leurs normales. */
function join(list: Baked[], origin: Vector3 | null) {
  const total = list.reduce((n, b) => n + b.position.length / 3, 0)
  const [position, normal, uv] = [new Float32Array(total * 3), new Float32Array(total * 3), new Float32Array(total * 2)]
  const index = new Uint32Array(list.reduce((n, b) => n + b.index.length, 0))
  let [v, f] = [0, 0]
  for (const b of list) {
    position.set(b.position, v * 3)
    normal.set(b.normal, v * 3)
    uv.set(b.uv, v * 2)
    const flip = inside(b)
    for (let i = 0; i < b.index.length; i += 3) {
      index[f + i] = b.index[i]! + v
      index[f + i + 1] = b.index[i + (flip ? 2 : 1)]! + v
      index[f + i + 2] = b.index[i + (flip ? 1 : 2)]! + v
    }
    v += b.position.length / 3
    f += b.index.length
  }
  if (origin)
    for (let i = 0; i < position.length; i += 3) {
      position[i]! -= origin.x
      position[i + 1]! -= origin.y
      position[i + 2]! -= origin.z
    }
  const g = new BufferGeometry()
  g.setAttribute('position', new BufferAttribute(position, 3))
  g.setAttribute('normal', new BufferAttribute(normal, 3))
  g.setAttribute('uv', new BufferAttribute(uv, 2))
  g.setIndex(new BufferAttribute(index, 1))
  return g
}

function inside({ index, position, normal }: Baked) {
  const [a, b, c, n] = [new Vector3(), new Vector3(), new Vector3(), new Vector3()]
  let sum = 0
  const step = Math.max(3, Math.floor(index.length / 600) * 3)
  for (let i = 0; i < index.length; i += step) {
    a.fromArray(position, index[i]! * 3)
    b.fromArray(position, index[i + 1]! * 3).sub(a)
    c.fromArray(position, index[i + 2]! * 3).sub(a)
    sum += Math.sign(b.cross(c).dot(n.fromArray(normal, index[i]! * 3)))
  }
  return sum < 0
}

function lookOf(m: Raw, files: Map<string, Uint8Array>): Look {
  const prop = (name: string, other: number) => m.props.get(name) ?? other
  const file = (slot: string) => files.get(m.maps.get(slot) ?? '')
  const glass = m.blend === 1 && /windscreen|glass|vetr/i.test(`${m.shader} ${m.name}`)
  const diffuse = file('txDiffuse')
  const detail = prop('useDetail', 0) > 0 ? file('txDetail') : undefined
  const shine = Math.min(1, prop('ksSpecular', 0.2)) * Math.min(1, prop('ksSpecularEXP', 20) / 60)
  return {
    name: m.name,
    color: new Color('#ffffff'),
    map: diffuse && !glass ? texture(diffuse) : null,
    detail: detail && !glass ? texture(detail) : null,
    repeat: prop('detailUVMultiplier', 1),
    roughness: /tyre/i.test(m.shader) ? 0.9 : detail ? 0.3 : Math.max(0.28, 0.85 - shine * 0.6),
    metalness: 0,
    glass,
    cutout: m.cutout || m.blend === 2,
  }
}

const isDds = (data: Uint8Array) => data[0] === 0x44 && data[1] === 0x44 && data[2] === 0x53

/** three ne lit pas le format BC7 des mods récents. */
function bc7Mips(data: Uint8Array): Texture | null {
  const v = new DataView(data.buffer, data.byteOffset, data.byteLength)
  if (String.fromCharCode(...data.subarray(84, 88)) !== 'DX10' || ![97, 98, 99].includes(v.getUint32(128, true))) return null
  const mips: { data: Uint8Array; width: number; height: number }[] = []
  let [height, width, at] = [v.getUint32(12, true), v.getUint32(16, true), 148]
  for (let n = Math.max(1, v.getUint32(28, true)); n > 0; n -= 1) {
    const size = Math.ceil(width / 4) * Math.ceil(height / 4) * 16
    if (at + size > data.length) break
    mips.push({ data: data.slice(at, at + size), width, height })
    at += size
    ;[width, height] = [Math.max(1, width >> 1), Math.max(1, height >> 1)]
  }
  if (!mips.length) return null
  const t = new CompressedTexture(mips, mips[0]!.width, mips[0]!.height, RGBA_BPTC_Format)
  t.minFilter = mips.length > 1 ? LinearMipmapLinearFilter : LinearFilter
  return t
}

function texture(data: Uint8Array): Texture | null {
  const finish = (t: Texture) => {
    t.colorSpace = SRGBColorSpace
    t.wrapS = t.wrapT = RepeatWrapping
    t.flipY = false
    t.needsUpdate = true
    return t
  }
  try {
    if (isDds(data)) {
      const bc7 = bc7Mips(data)
      if (bc7) return finish(bc7)
      const d = new DDSLoader().parse(data.slice().buffer as ArrayBuffer, true)
      if (!d.format || !d.mipmaps?.length || !d.mipmaps[0]) return null
      const mips = d.mipmaps as { data: Uint8Array; width: number; height: number }[]
      const code = String.fromCharCode(...data.subarray(84, 88))
      const t = /^(DXT|DX10)/.test(code)
        ? new CompressedTexture(mips, d.width, d.height, d.format as never)
        : new DataTexture(mips[0]!.data, d.width, d.height, d.format as PixelFormat)
      t.magFilter = LinearFilter
      t.minFilter = mips.length > 1 || t instanceof DataTexture ? LinearMipmapLinearFilter : LinearFilter
      if (t instanceof DataTexture) t.generateMipmaps = true
      t.anisotropy = 4
      return finish(t)
    }
    const t = new Texture()
    void createImageBitmap(new Blob([data.slice()])).then((image) => {
      t.image = image
      finish(t)
      t.dispatchEvent({ type: 'ready' } as never)
    }, () => undefined)
    t.colorSpace = SRGBColorSpace
    return t
  } catch {
    return null
  }
}
