import { memo, useMemo } from 'react'
import type { Live, TrackMap } from '../api'
import { sectionAt } from '../format'

const MARGIN = 0.05

export function TrackView({ map, live }: { map: TrackMap; live: Live | null }) {
  const view = useMemo(() => {
    const [first] = map.outline
    if (!first) return null
    const box = { x0: first.x, x1: first.x, z0: first.z, z1: first.z }
    for (const { x, z } of map.outline) {
      box.x0 = Math.min(box.x0, x)
      box.x1 = Math.max(box.x1, x)
      box.z0 = Math.min(box.z0, z)
      box.z1 = Math.max(box.z1, z)
    }
    const pad = Math.max(box.x1 - box.x0, box.z1 - box.z0) * MARGIN
    return { x: box.x0 - pad, z: box.z0 - pad, w: box.x1 - box.x0 + 2 * pad, h: box.z1 - box.z0 + 2 * pad }
  }, [map])

  if (!view) {
    return (
      <p className="hint grid h-full min-h-60 place-items-center text-center">
        {live ? 'Le tracé apparaîtra après un tour complet.' : 'Le tracé du circuit s’affichera ici.'}
      </p>
    )
  }

  const size = Math.max(view.w, view.h * 2)
  const place = live && sectionAt(map.sections, live.pos)
  return (
    <div className="relative mx-auto" style={{ aspectRatio: view.w / view.h, maxHeight: 340 }}>
      <svg
        viewBox={`${view.x} ${view.z} ${view.w} ${view.h}`}
        className="absolute inset-0 size-full"
        role="img"
        aria-label="Tracé du circuit et position de la voiture"
      >
        <Outline map={map} width={size * 0.0095} />
        {live && (
          <circle
            cx={live.x}
            cy={live.z}
            r={size * 0.0095}
            className="fill-lap stroke-ground"
            strokeWidth={size * 0.0032}
          />
        )}
      </svg>
      {live && place && (
        <span
          className="tag absolute -translate-x-1/2 -translate-y-[160%] tag-solid"
          style={{
            left: `${((live.x - view.x) / view.w) * 100}%`,
            top: `${((live.z - view.z) / view.h) * 100}%`,
          }}
        >
          {place}
        </span>
      )}
    </div>
  )
}

/** Ne se redessine que si le circuit change, pas à chaque image. */
const Outline = memo(function Outline({ map, width }: { map: TrackMap; width: number }) {
  const [a, b] = map.outline
  if (!a || !b) return null
  // Trait clair en travers de la piste, sur la ligne de départ.
  const length = Math.hypot(b.x - a.x, b.z - a.z) || 1
  const nx = (-(b.z - a.z) / length) * width * 1.15
  const nz = ((b.x - a.x) / length) * width * 1.15
  return (
    <>
      <polygon
        points={map.outline.map((p) => `${p.x.toFixed(1)},${p.z.toFixed(1)}`).join(' ')}
        fill="none"
        className="stroke-track"
        strokeWidth={width}
        strokeLinejoin="round"
      />
      <line
        x1={a.x - nx} y1={a.z - nz} x2={a.x + nx} y2={a.z + nz}
        className="stroke-ink" strokeWidth={width * 0.34}
      />
    </>
  )
})
