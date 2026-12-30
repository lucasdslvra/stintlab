import { probable } from '../help'
import type { Difference } from '../setup'

interface Props {
  list: Difference[]
  empty: string
  /** Montre aussi ce que chaque changement devrait apporter et coûter. */
  effects?: boolean
}

export function Changes({ list, empty, effects }: Props) {
  if (list.length === 0) return <p>{empty}</p>
  return (
    <ul>
      {list.map((change) => {
        const { key, name, from, to } = change
        const effect = effects ? probable(change) : null
        return (
          <li key={key} className="border-b border-line py-1.75">
            <div className="flex flex-wrap items-center justify-between gap-x-3.5 gap-y-1">
              <span>{name}</span>
              <b className="tabular-nums">
                {from} → {to}
              </b>
            </div>
            {effect && (
              <p className="mt-0.5 text-sm text-muted">
                <b className="text-good">+</b> {effect.gain}
                <br />
                <b className="text-loss">−</b> {effect.cost}
              </p>
            )}
          </li>
        )
      })}
    </ul>
  )
}
