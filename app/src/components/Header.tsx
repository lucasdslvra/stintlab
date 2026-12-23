import { getCurrentWindow } from '@tauri-apps/api/window'

export type Screen = 'drive' | 'analyse' | 'tune' | 'compare' | 'setups' | 'history'

const STEPS: { label: string; screen?: Screen }[] = [
  { label: 'Rouler', screen: 'drive' },
  { label: 'Analyser', screen: 'analyse' },
  { label: 'Régler', screen: 'tune' },
  { label: 'Comparer', screen: 'compare' },
]
const LIBRARY: { label: string; screen?: Screen }[] = [
  { label: 'Setups', screen: 'setups' },
  { label: 'Historique', screen: 'history' },
  { label: 'Paramètres' },
]

interface Props {
  screen: Screen
  onNavigate: (screen: Screen) => void
  onChangeGame: () => void
}

export function Header({ screen, onNavigate, onChangeGame }: Props) {
  const links = (items: typeof STEPS) =>
    items.map(({ label, screen: target }) => (
      <button
        key={label}
        disabled={!target}
        title={target ? undefined : 'Pas encore disponible'}
        aria-current={target === screen ? 'page' : undefined}
        onClick={() => target && onNavigate(target)}
        className="px-4 text-[#d8d8d4] hover:text-white disabled:cursor-default disabled:text-[#8a8a85] aria-[current=page]:bg-accent aria-[current=page]:font-bold aria-[current=page]:text-ink"
      >
        {label}
      </button>
    ))

  return (
    <header data-tauri-drag-region className="flex min-h-13 shrink-0 bg-ink pl-8 text-white">
      <button
        onClick={onChangeGame}
        title="Changer de jeu"
        className="mr-7 self-center text-[21px] font-extrabold hover:text-accent"
      >
        StintLab
      </button>
      <nav aria-label="Étapes" className="flex">
        {links(STEPS)}
      </nav>
      <nav aria-label="Bibliothèque" className="ml-auto flex">
        {links(LIBRARY)}
      </nav>
      <WindowButtons />
    </header>
  )
}

export function WindowButtons() {
  return (
    <div className="ml-3 flex">
      <WindowButton label="Réduire" path="M2 7h10" onClick={() => getCurrentWindow().minimize()} />
      <WindowButton
        label="Agrandir"
        path="M2.5 2.5h9v9h-9z"
        onClick={() => getCurrentWindow().toggleMaximize()}
      />
      <WindowButton
        label="Fermer"
        path="M2.5 2.5l9 9M11.5 2.5l-9 9"
        onClick={() => getCurrentWindow().close()}
      />
    </div>
  )
}

function WindowButton(props: { label: string; path: string; onClick: () => Promise<void> }) {
  return (
    <button
      aria-label={props.label}
      onClick={() => void props.onClick()}
      className="grid w-11 place-items-center hover:bg-[#333]"
    >
      <svg width="14" height="14" viewBox="0 0 14 14" fill="none" stroke="currentColor" strokeWidth="1.6" aria-hidden>
        <path d={props.path} />
      </svg>
    </button>
  )
}
