import { useEffect, useState } from 'react'
import { api, type StreamDeck } from '../api'
import { Line } from './Line'

const TEXT: Record<StreamDeck['state'], string> = {
  no_software:
    'Une touche par question, avec l’essence, les écarts et les chronos en direct. Installe d’abord le logiciel Stream Deck d’Elgato, version 7.1 ou plus récente.',
  missing:
    'Une touche par question, avec l’essence, les écarts et les chronos en direct. Le logiciel Stream Deck, version 7.1 ou plus récente, te demandera de confirmer.',
  outdated: 'L’extension installée vient d’une autre version de StintLab. Mets-la à jour.',
  installed: 'Extension installée. Dans le logiciel Stream Deck, glisse les touches de la catégorie StintLab où tu veux.',
}

export function StreamDeckPlugin({ onProblem }: { onProblem: (problem: string) => void }) {
  const [deck, setDeck] = useState<StreamDeck | null>(null)
  useEffect(() => {
    const read = () => void api.streamDeck().then(setDeck)
    read()
    const timer = setInterval(read, 2000)
    return () => clearInterval(timer)
  }, [])
  if (!deck) return null
  const install = () =>
    api.installStreamDeck().then(
      () => onProblem(''),
      (reason) => onProblem(`L’extension Stream Deck n’a pas pu être ouverte. ${String(reason)}`),
    )
  const { state, connected } = deck
  return (
    <Line title="Stream Deck" text={state === 'installed' && connected ? 'Connecté : tes touches suivent StintLab.' : TEXT[state]}>
      {(state === 'missing' || state === 'outdated') && (
        <button className="btn self-center" onClick={() => void install()}>
          {state === 'missing' ? 'Installer l’extension' : 'Mettre à jour'}
        </button>
      )}
    </Line>
  )
}
