import { useEffect, useRef } from 'react'
import uPlot from 'uplot'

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
  height: number
  stepped?: boolean
  onCursor: (index: number | null) => void
}

const INK = '#111'
const REFERENCE = '#2b62e0'

/** Une courbe de télémétrie. Le curseur est commun à toutes celles à l'écran. */
export function Plot({ data, range, scale, bands, height, stepped, onCursor }: Props) {
  const host = useRef<HTMLDivElement>(null)
  // uPlot vit hors de React : il lit toujours les dernières valeurs ici.
  const latest = useRef({ range, bands, onCursor })
  latest.current = { range, bands, onCursor }
  const plot = useRef<uPlot>(null)
  const [min, max] = scale ?? []

  useEffect(() => {
    const element = host.current!
    const paths = stepped ? uPlot.paths.stepped!({ align: 1 }) : undefined
    const line = (stroke: string) => ({ stroke, width: 2, paths, points: { show: false } })
    const chart = new uPlot(
      {
        width: element.clientWidth,
        height,
        legend: { show: false },
        padding: [4, 0, 4, 0],
        cursor: { y: false, drag: { x: false, y: false }, points: { size: 8 }, sync: { key: 'tour' } },
        axes: [{ show: false }, { show: false }],
        scales: {
          x: { time: false, range: () => latest.current.range },
          y: min === undefined || max === undefined ? {} : { range: [min, max] },
        },
        series: [{}, line(INK), ...(data.length > 2 ? [line(REFERENCE)] : [])],
        hooks: {
          drawClear: [
            (u) => {
              for (const { from, to, color } of latest.current.bands) {
                const x = u.valToPos(from, 'x', true)
                u.ctx.fillStyle = color
                u.ctx.fillRect(x, u.bbox.top, u.valToPos(to, 'x', true) - x, u.bbox.height)
              }
            },
          ],
          setCursor: [(u) => latest.current.onCursor(u.cursor.idx ?? null)],
        },
      },
      data,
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
    // `data` est suivi plus bas : seul son nombre de séries impose de recréer.
  }, [height, stepped, min, max, data.length])

  useEffect(() => {
    plot.current?.setData(data)
  }, [data, range, bands])

  return <div ref={host} className="min-w-0 border-b border-[#c8c8c4]" />
}
