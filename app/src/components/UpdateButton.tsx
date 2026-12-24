import { num } from '../format'
import type { Updates } from '../update'

interface Props {
  updates: Updates
  /** Le jeu envoie des tours : l'installation couperait l'enregistrement. */
  driving: boolean
}

/** N'apparaît que si une nouvelle version attend. */
export function UpdateButton({ updates: { state, install }, driving }: Props) {
  if (state.step === 'loading')
    return (
      <span className="tag" role="status">
        Mise à jour{state.share === null ? '…' : ` : ${num(state.share * 100)} %`}
      </span>
    )
  if (state.step !== 'ready' && state.step !== 'broken') return null
  if (driving) return <span className="tag">Version {state.version} : à installer après ta séance</span>
  return (
    <button
      className="tag min-h-9 bg-accent hover:underline"
      title="StintLab se ferme, s’installe et se rouvre"
      onClick={() => void install()}
    >
      {state.step === 'broken' ? 'Mise à jour ratée, réessayer' : `Installer la version ${state.version}`}
    </button>
  )
}
