import Image, { type StaticImageData } from 'next/image'

export function Artwork({
  src,
  size,
  eager = false,
}: {
  src: StaticImageData
  size: number
  eager?: boolean
}) {
  return (
    <Image
      className="artwork"
      alt=""
      src={src}
      width={size}
      height={size}
      draggable={false}
      loading={eager ? 'eager' : 'lazy'}
      fetchPriority={eager ? 'high' : 'auto'}
      placeholder="blur"
    />
  )
}
