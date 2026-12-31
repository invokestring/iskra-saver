import { useState, useEffect } from 'react'

export function useClock(interval = 1000) {
  const [now, setNow] = useState(Date.now)
  useEffect(() => {
    let timer: number | undefined
    function tick() {
      const time = Date.now()
      setNow(time)
      timer = window.setTimeout(tick, interval - (time % interval))
    }
    function resume() {
      clearTimeout(timer)
      if (!document.hidden) tick()
    }
    resume()
    document.addEventListener('visibilitychange', resume)
    return () => {
      clearTimeout(timer)
      document.removeEventListener('visibilitychange', resume)
    }
  }, [interval])
  return now
}
