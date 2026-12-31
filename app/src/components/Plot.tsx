import { useEffect, useMemo, useRef } from 'react'
import uPlot from 'uplot'
import type { Excursion } from '../api'

/** Repère posé par le pilote. `on` : dans le tour affiché. */
export interface Pin {
  at: number
  on: boolean
}

export interface Band {
  from: number
  to: number
  color: string
}

interface Props {
  /** Abscisses, puis le tour, puis la référence si elle existe. */
  data: uPlot.AlignedData
  range: [number, number]
  /** Bornes verticales fixes. Sans elles, la courbe s'ajuste. */
  scale?: [number, number]
  bands: Band[]
  /** Sorties de piste, sur l'axe des abscisses. */
  offs?: Excursion[]
  /** Traits verticaux, sur l'axe des abscisses. */
  marks?: number[]
  pins?: Pin[]
  height: number
  stepped?: boolean
  onCursor?: (index: number | null) => void
}

// Un canvas ne lit pas les variables CSS : mêmes couleurs que styles.css.
const LAP = '#f0f2f4'
const REFERENCE = '#4fa9d6'
const OFF = '#ec7168'
const OFF_ZONE = '#ec716826'
const MARK = '#2d3237'
const PIN = '#b79bf0'
const PIN_ELSEWHERE = '#b79bf059'

/** Une courbe de télémétrie. Le curseur est commun à toutes celles à l'écran. */
export function Plot({ data, range, scale, bands, offs, marks, pins, height, stepped, onCursor }: Props) {
  // Le tour passe par-dessus la référence.
  const layers = useMemo(
    (): uPlot.AlignedData => (data.length > 2 ? [data[0], data[2]!, data[1]!] : data),
    [data],
  )
  const host = useRef<HTMLDivElement>(null)
  // uPlot vit hors de React : il lit toujours les dernières valeurs ici.
  const latest = useRef({ range, bands, offs, marks, pins, onCursor })
  latest.current = { range, bands, offs, marks, pins, onCursor }
  const plot = useRef<uPlot>(null)
  const [min, max] = scale ?? []

  useEffect(() => {
    const element = host.current!
    const paths = stepped ? uPlot.paths.stepped!({ align: 1 }) : undefined
    const line = (stroke: string) => ({ stroke, width: 1.4, paths, points: { show: false } })
    const chart = new uPlot(
      {
        width: element.clientWidth,
        height,
        legend: { show: false },
        padding: [4, 0, 4, 0],
        cursor: { y: false, drag: { x: false, y: false }, points: { size: 6 }, sync: { key: 'tour' } },
        axes: [{ show: false }, { show: false }],
        scales: {
          x: { time: false, range: () => latest.current.range },
          y: min === undefined || max === undefined ? {} : { range: [min, max] },
        },
        series: [{}, ...(data.length > 2 ? [line(REFERENCE)] : []), line(LAP)],
        hooks: {
          drawClear: [
            (u) => {
              for (const { from, to, color } of latest.current.bands) {
                const x = u.valToPos(from, 'x', true)
                u.ctx.fillStyle = color
                u.ctx.fillRect(x, u.bbox.top, u.valToPos(to, 'x', true) - x, u.bbox.height)
              }
              for (const { from, to } of latest.current.offs ?? []) {
                const x = Math.round(u.valToPos(from, 'x', true))
                u.ctx.fillStyle = OFF_ZONE
                if (to > from) u.ctx.fillRect(x, u.bbox.top, u.valToPos(to, 'x', true) - x, u.bbox.height)
                u.ctx.fillStyle = OFF
                u.ctx.fillRect(x, u.bbox.top, 2 * devicePixelRatio, u.bbox.height)
              }
              u.ctx.fillStyle = MARK
              for (const mark of latest.current.marks ?? [])
                u.ctx.fillRect(Math.round(u.valToPos(mark, 'x', true)), u.bbox.top, devicePixelRatio, u.bbox.height)
              for (const { at, on } of latest.current.pins ?? []) {
                u.ctx.fillStyle = on ? PIN : PIN_ELSEWHERE
                u.ctx.fillRect(Math.round(u.valToPos(at, 'x', true)), u.bbox.top, 2 * devicePixelRatio, u.bbox.height)
              }
            },
          ],
          setCursor: [(u) => latest.current.onCursor?.(u.cursor.idx ?? null)],
        },
      },
      layers,
      element,
    )
    plot.current = chart
    const resize = new ResizeObserver(() => chart.setSize({ width: element.clientWidth, height }))
    resize.observe(element)
    return () => {
      resize.disconnect()
      chart.destroy()
      plot.current = null
    }
    // `layers` est suivi plus bas : seul son nombre de séries impose de recréer.
  }, [height, stepped, min, max, data.length])

  useEffect(() => {
    plot.current?.setData(layers)
  }, [layers, range, bands, offs, marks, pins])

  return <div ref={host} className="min-w-0" />
}
