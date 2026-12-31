export const timing = {
  press: 0.08,
  fade: 0.16,
  control: 0.24,
  page: 0.32,
} as const
export const motionStyle = Object.fromEntries(
  Object.entries(timing).map(([name, duration]) => ['--motion-' + name, duration + 's']),
)
export const rubberBand = { bounceStiffness: 520, bounceDamping: 48 }
