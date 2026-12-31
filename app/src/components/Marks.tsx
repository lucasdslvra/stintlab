import type { Corner, LapTrace, Mark, OtherLap } from '../api'
import { cornerName, num } from '../format'
import { cornerAt } from '../marks'

interface Props {
  marks: Mark[]
  corners: Corner[]
  /** Les tours qui ont des courbes. */
  laps: (LapTrace | OtherLap)[]
  onShow: (mark: Mark) => void
  onDelete: (id: number) => void
}

/** Ce que le pilote a marqué en roulant, avec le bouton « Marque ce moment ». */
export function Marks({ marks, corners, laps, onShow, onDelete }: Props) {
  if (marks.length === 0) return null
  return (
    <section>
      <h2 className="h2">Tes repères</h2>
      <ul>
        {marks.map((mark) => {
          const corner = cornerAt(corners, mark.pos)
          const place = corner ? cornerName(corner) : `À ${num(mark.pos * 100)} % du tour`
          return (
            <li key={mark.id} className="line">
              <span className="key bg-mark" aria-hidden />
              <span className="min-w-0 flex-1">
                <b>{place}</b> <span className="hint">{lapText(mark.lap, laps)}</span>
              </span>
              <button className="btn-outline" aria-label={`Voir le repère, ${place}`} onClick={() => onShow(mark)}>
                Voir
              </button>
              <button className="btn-outline" aria-label={`Supprimer le repère, ${place}`} onClick={() => onDelete(mark.id)}>
                Supprimer
              </button>
            </li>
          )
        })}
      </ul>
    </section>
  )
}

function lapText(lap: number | null, laps: Props['laps']) {
  if (lap === null) return 'Tour non terminé, sans courbes'
  const found = laps.find((l) => l.number === lap)
  if (!found) return `Tour ${lap}, sans courbes`
  return 'status' in found ? `Tour ${lap}, non valide` : `Tour ${lap}`
}
