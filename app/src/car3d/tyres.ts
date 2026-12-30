/** Quatre pneus dessinés un par un : gomme sur le flanc, températures sur la bande de roulement. */
import {
  CanvasTexture, Color, CylinderGeometry, BoxGeometry, DirectionalLight, DoubleSide, Float32BufferAttribute, Group, LatheGeometry, Mesh,
  MeshStandardMaterial, NeutralToneMapping, PerspectiveCamera, RepeatWrapping, RingGeometry, Scene, SRGBColorSpace, Vector2, WebGLRenderer,
} from 'three'
import { GUMS, type Gum } from '../gum'
import type { RealCar } from './kn5'
import { heat, paint as detail, studio } from './scene'

const R = 0.33
const RIM = 0.222
const HALF = 0.145

function sheet(w: number, h: number, draw: (c: CanvasRenderingContext2D) => void) {
  const canvas = document.createElement('canvas')
  canvas.width = w
  canvas.height = h
  draw(canvas.getContext('2d')!)
  const t = new CanvasTexture(canvas)
  t.colorSpace = SRGBColorSpace
  t.anisotropy = 8
  return t
}

/** Un morceau de bande de roulement, répété autour du pneu. */
const tread = (kind: 'slick' | 'semi' | 'wet') => {
  const t = sheet(64, 256, (c) => {
    c.fillStyle = '#fff'
    c.fillRect(0, 0, 64, 256)
    c.strokeStyle = c.fillStyle = '#17191b'
    if (kind === 'slick') return
    for (const y of kind === 'wet' ? [84, 128, 172] : [104, 152]) c.fillRect(0, y - 5, 64, 10)
    c.lineWidth = kind === 'wet' ? 9 : 6
    c.beginPath()
    for (const s of [-1, 1]) {
      c.moveTo(8, 128 + s * (kind === 'wet' ? 44 : 60))
      c.lineTo(52, 128 + s * 112)
    }
    c.stroke()
  })
  t.wrapS = RepeatWrapping
  t.repeat.set(26, 1)
  return t
}

/** Le flanc : un trait de couleur et le nom de la gomme, comme sur un vrai pneu. */
const flank = (gum: Gum, text: string) => sheet(768, 768, (c) => {
  const { color } = GUMS[gum]
  c.translate(384, 384)
  c.strokeStyle = c.fillStyle = color
  c.lineWidth = 15
  const r = 384 * 0.865
  const size = 58
  c.font = `600 ${size}px "IBM Plex Sans Variable", "Segoe UI", sans-serif`
  c.textAlign = 'center'
  c.textBaseline = 'middle'
  const letters = [...(text.length > 15 ? `${text.slice(0, 14).trim()}…` : text).toUpperCase()]
  const steps = letters.map((l) => (c.measureText(l).width + 7) / r)
  const whole = steps.reduce((a, b) => a + b, 0)
  for (const mid of [-Math.PI / 2, Math.PI / 2]) {
    let a = mid - whole / 2
    letters.forEach((l, i) => {
      a += steps[i]! / 2
      c.save()
      c.rotate(a + Math.PI / 2)
      c.translate(0, -r)
      c.fillText(l, 0, 0)
      c.restore()
      a += steps[i]! / 2
    })
    c.beginPath()
    c.arc(0, 0, r, mid + whole / 2 + 0.12, mid + Math.PI - whole / 2 - 0.12)
    c.stroke()
  }
})

export interface TyreView {
  canvas: HTMLCanvasElement
  /** 0 à 3 : avant gauche, avant droit, arrière gauche, arrière droit. */
  wheel: number
  gum: Gum
  /** Écrit sur le flanc. */
  text: string
  /** `null` tant que le jeu ne donne rien. */
  temps: [inner: number, middle: number, outer: number] | null
}

/** Un seul rendu pour les quatre pneus, et seulement quand quelque chose change. */
export function createTyres() {
  const renderer = new WebGLRenderer({ antialias: true, alpha: true })
  renderer.toneMapping = NeutralToneMapping
  const scene = new Scene()
  const env = studio(renderer)
  scene.environment = env.texture
  scene.environmentIntensity = 0.9
  const key = new DirectionalLight('#ffffff', 1.5)
  key.position.set(-1.5, 2.2, 2.4)
  scene.add(key)
  const camera = new PerspectiveCamera(24, 1, 0.1, 10)
  camera.position.set(0, 0.42, 2.05)
  camera.lookAt(0, 0, 0)

  // Le flanc extérieur est du côté -Y du profil.
  const side: [number, number][] = [[RIM, -HALF + 0.02], [RIM + 0.012, -HALF + 0.004], [0.27, -HALF - 0.004], [0.305, -HALF + 0.004], [0.32, -HALF + 0.018]]
  const flat = Array.from({ length: 25 }, (_, i): [number, number] => {
    const y = -0.118 + (0.236 * i) / 24
    return [R - 0.006 * (y / 0.118) ** 2, y]
  })
  const line = [...side, ...flat, ...side.map(([r, y]): [number, number] => [r, -y]).reverse()]
  const rubber = new LatheGeometry(line.map(([r, y]) => new Vector2(r, y)), 96)
  const uv = rubber.attributes.uv!
  for (let i = 0; i < uv.count; i += 1) uv.setY(i, (rubber.attributes.position!.getY(i) + HALF + 0.01) / (2 * HALF + 0.02))
  const paint = new Float32BufferAttribute(new Float32Array(uv.count * 3), 3)
  rubber.setAttribute('color', paint)
  const skin = new MeshStandardMaterial({ vertexColors: true, roughness: 0.82, metalness: 0, side: DoubleSide })
  const treads = new Map<string, CanvasTexture>()
  const flanks = new Map<string, CanvasTexture>()

  const wheel = new Group()
  const body = new Group()
  body.add(new Mesh(rubber, skin))
  const face = new MeshStandardMaterial({ transparent: true, roughness: 0.7, polygonOffset: true, polygonOffsetFactor: -2 })
  const ring = new Mesh(new RingGeometry(RIM + 0.012, 0.312, 96), face)
  ring.rotation.x = Math.PI / 2
  ring.position.y = -HALF - 0.0055
  body.add(ring)
  const metal = new MeshStandardMaterial({ color: '#a4acb3', roughness: 0.4, metalness: 0.55, side: DoubleSide })
  const dark = new MeshStandardMaterial({ color: '#15181a', roughness: 0.6, metalness: 0.5, side: DoubleSide })
  const lip = new LatheGeometry([[RIM + 0.004, -HALF + 0.004], [RIM - 0.008, -HALF + 0.002], [RIM - 0.016, -HALF + 0.03], [RIM - 0.02, 0.1]].map(([r, y]) => new Vector2(r, y)), 72)
  body.add(new Mesh(lip, metal))
  const back = new Mesh(new CylinderGeometry(RIM - 0.018, RIM - 0.018, 0.01, 48), dark)
  back.position.y = 0.05
  const hub = new Mesh(new CylinderGeometry(0.034, 0.04, 0.035, 32), metal)
  hub.position.y = -HALF + 0.045
  const nut = new Mesh(new CylinderGeometry(0.017, 0.017, 0.03, 6), dark)
  nut.position.y = -HALF + 0.022
  body.add(back, hub, nut)
  const spoke = new BoxGeometry(0.172, 0.018, 0.02)
  spoke.translate(0.118, 0, 0)
  for (let i = 0; i < 10; i += 1) {
    const s = new Mesh(spoke, metal)
    s.position.y = -HALF + 0.042
    s.rotation.y = (i / 10) * Math.PI * 2
    s.rotateZ(0.07)
    body.add(s)
  }
  body.rotation.z = -Math.PI / 2
  wheel.add(body)
  scene.add(wheel)

  const black = new Color('#1b1e20')
  const plain = new Color('#24282b')
  const c = new Color()
  function color(temps: TyreView['temps']) {
    const [inner, middle, outer] = [0, 1, 2].map((i) => (temps ? plain.clone().lerp(heat(temps[i]!), 0.36) : plain)) as [Color, Color, Color]
    const y = rubber.attributes.position!
    for (let i = 0; i < y.count; i += 1) {
      const at = y.getY(i)
      if (Math.abs(at) > 0.119) c.copy(black)
      else {
        // Trois bandes nettes, avec un court fondu entre elles.
        const k = at / 0.118
        const t = Math.min(1, Math.max(0, (Math.abs(k) - 0.27) / 0.12))
        c.copy(middle).lerp(k < 0 ? outer : inner, t)
      }
      paint.setXYZ(i, c.r, c.g, c.b)
    }
    paint.needsUpdate = true
  }

  /** Les quatre roues de la voiture du jeu, avec ses textures. */
  let real: { car: RealCar; holds: Group[]; heat: { value: Color[] }; warm: { value: number }; drop(): void } | null = null
  let late = 0
  function wear(car: RealCar | null, again: () => void) {
    if (car === (real?.car ?? null)) return
    real?.drop()
    real = null
    if (!car) return
    const uHeat = { value: [new Color(), new Color(), new Color()] }
    const uWarm = { value: 0 }
    const mats: MeshStandardMaterial[] = []
    const scale = R / Math.max(...car.radius)
    const holds = [0, 1, 2, 3].map((w) => {
      const hold = new Group()
      const [radius, width] = [car.radius[w < 2 ? 0 : 1], car.width[w < 2 ? 0 : 1]]
      for (const { geometry, look, corner, wheel: turns } of car.pieces) {
        if (corner !== w || !turns) continue
        const m = new MeshStandardMaterial({ map: look.map, color: look.color, roughness: look.roughness, metalness: look.metalness, side: DoubleSide, alphaTest: look.cutout ? 0.4 : 0 })
        if (look.detail) detail(m, look.detail, look.repeat)
        for (const t of [look.map, look.detail]) t?.addEventListener('ready' as never, (() => { late += 1; again() }) as never)
        const before = m.onBeforeCompile
        const inherited = m.customProgramCacheKey()
        m.onBeforeCompile = (s, r) => {
          before.call(m, s, r)
          s.uniforms.uHeat = uHeat
          s.uniforms.uWarm = uWarm
          s.uniforms.uSize = { value: new Vector2(radius, width / 2) }
          s.uniforms.uOut = { value: w % 2 ? -1 : 1 }
          s.vertexShader = s.vertexShader.replace('#include <common>', '#include <common>\nvarying vec3 vAt;').replace('#include <begin_vertex>', '#include <begin_vertex>\nvAt = position;')
          s.fragmentShader = s.fragmentShader
            .replace('#include <common>', '#include <common>\nvarying vec3 vAt;\nuniform vec3 uHeat[3];\nuniform float uWarm;\nuniform vec2 uSize;\nuniform float uOut;')
            .replace('#include <color_fragment>', `#include <color_fragment>
              float side = vAt.x * uOut / uSize.y;
              float on = smoothstep(0.93, 0.95, length(vAt.yz) / uSize.x) * (1.0 - smoothstep(0.8, 0.86, abs(side)));
              vec3 warm = mix(uHeat[1], side > 0.0 ? uHeat[2] : uHeat[0], smoothstep(0.24, 0.32, abs(side)));
              diffuseColor.rgb = mix(diffuseColor.rgb, warm, on * uWarm);`)
        }
        m.customProgramCacheKey = () => `${inherited}|roue|${look.detail ? look.repeat : ''}`
        mats.push(m)
        hold.add(new Mesh(geometry, m))
      }
      hold.scale.setScalar(scale)
      hold.visible = false
      return hold
    })
    // Une roue vide : on garde les pneus génériques.
    if (holds.some((h) => h.children.length === 0)) return
    scene.add(...holds)
    real = {
      car, holds, heat: uHeat, warm: uWarm,
      drop() {
        scene.remove(...holds)
        for (const m of mats) {
          m.map?.dispose()
          m.dispose()
        }
        for (const p of car.pieces) if (p.wheel) {
          p.geometry.dispose()
          p.look.detail?.dispose()
        }
      },
    }
  }

  const ids = new WeakMap<RealCar, number>()
  let count = 0
  const drawn = new WeakMap<HTMLCanvasElement, string>()
  return {
    /** `car` : la voiture lue dans le jeu, ou `null` pour les pneus génériques. Répond si ses roues sont montrées. */
    draw(views: TyreView[], car: RealCar | null, again: () => void): boolean {
      wear(car, again)
      if (real && !ids.has(real.car)) ids.set(real.car, (count += 1))
      for (const { canvas, gum, text, temps, wheel: at } of views) {
        const left = at % 2 === 0
        const css = canvas.clientWidth
        const high = canvas.clientHeight
        const ratio = Math.min(2, devicePixelRatio || 1)
        const state = [css, high, ratio, left, gum, text, real ? `${ids.get(real.car)}/${late}` : 0, temps].join()
        if (!css || !high || drawn.get(canvas) === state) continue
        drawn.set(canvas, state)
        const [w, h] = [Math.round(css * ratio), Math.round(high * ratio)]
        renderer.setSize(w, h, false)
        camera.aspect = w / h
        camera.updateProjectionMatrix()
        const { tread: kind } = GUMS[gum]
        if (!treads.has(kind)) treads.set(kind, tread(kind))
        const mark = `${gum}|${text}`
        if (!flanks.has(mark)) flanks.set(mark, flank(gum, text))
        skin.map = treads.get(kind)!
        face.map = flanks.get(mark)!
        color(temps)
        // Vu de l'arrière : le flanc extérieur part vers la gauche à gauche, vers la droite à droite.
        body.rotation.z = left ? -Math.PI / 2 : Math.PI / 2
        wheel.rotation.y = left ? 0.78 : -0.78
        wheel.visible = !real
        real?.holds.forEach((hold, i) => {
          hold.visible = i === at
          hold.rotation.y = Math.PI + wheel.rotation.y
        })
        if (real) real.warm.value = temps ? 0.36 : 0
        if (temps) real?.heat.value.forEach((h, i) => h.copy(heat(temps[i]!)))
        renderer.render(scene, camera)
        canvas.width = w
        canvas.height = h
        canvas.getContext('2d')!.drawImage(renderer.domElement, 0, 0)
      }
      return real !== null
    },
    dispose() {
      real?.drop()
      real = null
      scene.traverse((o) => {
        if (!(o instanceof Mesh)) return
        o.geometry.dispose()
        o.material.dispose()
      })
      for (const t of [...treads.values(), ...flanks.values()]) t.dispose()
      env.dispose()
      renderer.dispose()
      renderer.forceContextLoss()
    },
  }
}
