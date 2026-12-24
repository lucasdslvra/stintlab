import type { Corner } from '../api'
import { braking } from '../driving'
import { cornerName, num } from '../format'

/** Gain qui vaut la peine d'être montré, en mètres. */
const WORTH_M = 5

interface Props {
  corners: Corner[]
  selected: number
  onSelect: (corner: number) => void
}

export function BrakingTable({ corners, selected, onSelect }: Props) {
  const rows = corners.flatMap((corner) => {
    const brake = braking(corner)
    return brake ? [{ corner, brake }] : []
  })
  if (rows.length === 0) return <p>Aucun freinage régulier trouvé sur ces tours.</p>
  const enough = rows[0]!.corner.passes.length > 2
  return (
    <div>
      <h2 className="h2">Assistant de freinage</h2>
      <p className="hint mt-0.5 mb-2.5">
        {enough
          ? 'Où tu commences à freiner, en mètres avant la corde, là où tu roules le plus lentement.'
          : 'Il faut au moins trois tours valides pour dire où tu peux freiner plus tard.'}
      </p>
      <table className="table">
        <thead>
          <tr>
            {['Virage', 'En moyenne', 'D’un tour à l’autre', 'Meilleur passage', 'À gagner'].map((h) => (
              <th key={h}>{h}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map(({ corner, brake }) => (
            <tr key={corner.number} className={corner.number === selected ? 'bg-mist' : ''}>
              <td>
                <button
                  className="min-h-8 text-left font-bold underline-offset-3 hover:underline"
                  onClick={() => onSelect(corner.number)}
                >
                  {corner.name && `${corner.number}. `}
                  {cornerName(corner)}
                </button>
              </td>
              <td>{num(brake.mean)} m</td>
              <td>± {num(brake.spread)} m</td>
              <td>{num(brake.best)} m</td>
              <td>
                {enough && brake.gain >= WORTH_M ? (
                  <b className="tag bg-accent">{num(brake.gain)} m plus tard</b>
                ) : (
                  '–'
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="hint mt-3">
        « À gagner » compare ta moyenne à ton propre meilleur passage : ce point de freinage, tu l’as déjà réussi.
      </p>
    </div>
  )
}
