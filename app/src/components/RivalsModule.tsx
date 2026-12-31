import { useEffect, useState } from 'react'
import { api, type Spotter } from '../api'

const TEXT = {
  missing:
    'Assetto Corsa ne montre les autres voitures qu’à un module installé chez lui. StintLab peut l’ajouter dans son dossier apps, sans rien remplacer, et l’enlever quand tu veux. Avec Custom Shaders Patch, il montre aussi l’essence et l’usure des pneus des IA.',
  outdated: 'Le module installé dans le jeu est incomplet ou vient d’une autre version de StintLab. Mets-le à jour.',
  foreign: 'Un dossier apps\\python\\StintLabSpotter ou apps\\lua\\StintLabSpotter qui n’est pas à StintLab existe déjà dans le jeu. StintLab n’y touche pas.',
  installed:
    'Module installé. À activer une fois dans le jeu : Options, Général, Modules d’interface (UI Modules), coche StintLabSpotter, puis relance le jeu.',
}

/** Le module qui montre les adversaires : à ajouter au jeu, ou à enlever. */
export function RivalsModule() {
  const [spotter, setSpotter] = useState<Spotter | null>(null)
  const [problem, setProblem] = useState('')
  useEffect(() => {
    const read = () => void api.spotter().then(setSpotter, () => {})
    read()
    const timer = setInterval(read, 2000)
    return () => clearInterval(timer)
  }, [])
  if (!spotter) return null
  const { state, seeing } = spotter
  const set = (on: boolean) =>
    api.setSpotter(on).then(
      (next) => {
        setSpotter(next)
        setProblem('')
      },
      (reason) => setProblem(`Le module n’a pas pu être ${on ? 'installé' : 'enlevé'}. ${String(reason)}`),
    )
  return (
    <div className="line">
      <div className="min-w-0 flex-1">
        <b>Écarts automatiques</b>
        <p className="hint">
          {!state
            ? 'Le dossier d’Assetto Corsa est introuvable : StintLab ne peut pas y ajouter le module qui montre les autres voitures.'
            : state === 'installed' && seeing
              ? 'Le module du jeu montre les autres voitures.'
              : TEXT[state]}
        </p>
        {problem && <p role="alert" className="text-loss-ink">{problem}</p>}
      </div>
      {(state === 'missing' || state === 'outdated') && (
        <button className="btn-outline" onClick={() => void set(true)}>
          {state === 'missing' ? 'Ajouter au jeu' : 'Mettre à jour'}
        </button>
      )}
      {(state === 'installed' || state === 'outdated') && (
        <button className="btn-outline" onClick={() => void set(false)}>
          Enlever du jeu
        </button>
      )}
    </div>
  )
}
