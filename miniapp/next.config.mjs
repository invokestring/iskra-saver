import bundleAnalyzer from '@next/bundle-analyzer'

const withAnalyzer = bundleAnalyzer({
  enabled: process.env.ANALYZE === 'true',
  openAnalyzer: false,
  analyzerMode: 'json',
})

export default withAnalyzer({
  turbopack: { root: import.meta.dirname },
  output: 'export',
  images: { unoptimized: true },
  devIndicators: false,
})
