import { useEffect, useRef, useState, type ReactNode } from 'react'
import type { Car3D, Place, Pose } from '../car3d/scene'
import type { Driven } from '../car3d/driven'
import model from '../car3d/voiture.glb?url'
import type { Look } from '../look'
import { WHEELS } from '../pressures'
import { Car } from './Car'

/** Une voiture sans pièce visible montre celle qui s'en approche le plus. */
const REAL_NOTE: Partial<Record<Place, string>> = {
  spring: 'Ce modèle n’a pas de ressorts visibles : en bleu, ses bras et ses poussoirs.',
  damper: 'Ce modèle n’a pas d’amortisseurs visibles : en bleu, ses bras et ses poussoirs.',
  bump_stop: 'Ce modèle n’a pas de butées visibles : en bleu, ses bras et ses poussoirs.',
  anti_roll: 'Ce modèle n’a pas de barre visible : en bleu, ses bras et ses poussoirs.',
  diff: 'Le différentiel est dans la boîte de vitesses.',
}

interface Props {
  look: Look
  pose: Pose
  /** Intérieur, milieu, extérieur de chaque pneu du dernier stint. */
  temps: [number, number, number][] | null
  driven: Driven | null
  carName: string
  /** Ce qu'on lit à côté de chaque pneu, vu du dessus. */
  wheel: (i: number) => ReactNode
  /** Le pneu dont on règle la pression. */
  chosen: number | null
}

/** La voiture en 3D : la caméra va sur la pièce qu'on règle. */
export function Stage({ look, pose, temps, driven, carName, wheel, chosen }: Props) {
  const host = useRef<HTMLDivElement>(null)
  const labels = useRef<(HTMLDivElement | null)[]>([])
  const [scene, setScene] = useState<Car3D | null>(null)
  const [flat, setFlat] = useState(false)
  const { place, axle } = look
  const top = place === 'top'
  const real = driven?.car ?? null

  useEffect(() => {
    const canvas = document.createElement('canvas')
    canvas.setAttribute('aria-hidden', 'true')
    host.current!.append(canvas)
    let open = true
    let made: Car3D | null = null
    const start = async () => {
      const [{ createCar }, body] = await Promise.all([import('../car3d/scene'), fetch(model).then((r) => r.arrayBuffer())])
      if (!open) return
      const car = await createCar(canvas, body, (at) =>
        at.forEach(([x, y], i) => labels.current[i]?.style.setProperty('transform', `translate(${x}px, ${y}px)`)),
      )
      if (!open) return car.dispose()
      made = car
      setScene(car)
    }
    // Sans carte graphique utilisable, le dessin suffit.
    start().catch(() => open && setFlat(true))
    return () => {
      open = false
      made?.dispose()
      setScene(null)
      canvas.remove()
    }
  }, [])

  // Le premier réglage est en place sans mouvement.
  const settled = useRef<Car3D | null>(null)
  useEffect(() => scene?.show(real), [scene, real])
  const stance = JSON.stringify(pose)
  useEffect(() => scene?.pose(JSON.parse(stance) as Pose, settled.current === scene), [scene, stance])
  const heat = JSON.stringify(temps)
  useEffect(() => scene?.tyres(JSON.parse(heat) as Props['temps']), [scene, heat])
  useEffect(() => {
    scene?.focus(place, axle, settled.current === scene)
    settled.current = scene
  }, [scene, place, axle])

  const note = (real?.arms && REAL_NOTE[place]) || look.note
  return (
    <figure className={`stage ${top ? 'stage-top' : ''}`}>
      <div className="stage-bar">
        <b>{real ? carName : 'Voiture générique'}</b>
        <span className="hint text-sm">
          {driven === null
            ? 'Lecture du modèle de ta voiture…'
            : driven.car === null && driven.why === 'unreadable'
              ? 'Le modèle de ta voiture est protégé ou illisible.'
              : ''}
        </span>
      </div>
      <div className="stage-view">
        <div ref={host} className="absolute inset-0" />
        {flat && (
          <div className="absolute inset-0 grid place-items-center">
            <Car />
          </div>
        )}
        <div hidden={!top} className={flat ? 'stage-flat' : ''}>
          {WHEELS.map((name, i) => (
            <div
              key={name}
              ref={(e) => {
                labels.current[i] = e
              }}
              className={`stage-wheel ${i % 2 === 0 ? 'stage-left' : 'stage-right'}`}
              data-on={chosen === i}
            >
              <div>
                <div className="text-sm text-muted">{name}</div>
                {wheel(i)}
              </div>
            </div>
          ))}
        </div>
      </div>
      <figcaption>
        <div>
          <b>{look.title}</b>
          <div className="hint text-sm">{note}</div>
        </div>
        {scene && (
          <button className="btn-quiet pointer-events-auto" onClick={() => scene.recentre()}>
            Recentrer
          </button>
        )}
      </figcaption>
    </figure>
  )
}
