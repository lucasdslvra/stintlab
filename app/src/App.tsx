import { useState } from 'react'
import { useSnapshot, useTrackMap } from './api'
import { ContextBar } from './components/ContextBar'
import { Header, type Screen } from './components/Header'
import { Drive } from './screens/Drive'
import { History } from './screens/History'

export function App() {
  const [screen, setScreen] = useState<Screen>('drive')
  const snapshot = useSnapshot()
  const map = useTrackMap(snapshot?.map_version ?? 0)

  return (
    <div className="flex h-full flex-col">
      <Header screen={screen} onNavigate={setScreen} />
      {snapshot && (
        <>
          <ContextBar snapshot={snapshot} />
          <div className="flex-1 overflow-y-auto">
            {screen === 'drive' ? <Drive snapshot={snapshot} map={map} /> : <History />}
          </div>
        </>
      )}
    </div>
  )
}
