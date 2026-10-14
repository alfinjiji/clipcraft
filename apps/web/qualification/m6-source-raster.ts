/** Source detail required by canonical geometry at a disclosed approximate preview grid. */
import { geometry } from '@clipcraft/rendering';
import { videoRasterDimensions } from '@clipcraft/media-engine';
import type { Sequence, Transform } from '@clipcraft/project-schema';
import { adaptiveGrid } from './m6-adaptive-renderer';

export function sourceRasterBound(
  width: number,
  height: number,
  sequence: Sequence,
  transforms: Transform[],
  gridWidth: number,
  gridHeight: number,
) {
  adaptiveGrid(sequence.width, sequence.height, 'full');
  videoRasterDimensions(width, height, 'original');
  if (
    !Number.isSafeInteger(gridWidth) ||
    !Number.isSafeInteger(gridHeight) ||
    gridWidth < 1 ||
    gridHeight < 1 ||
    gridWidth > sequence.width ||
    gridHeight > sequence.height ||
    !transforms.length
  )
    throw new Error('Invalid source projection grid.');
  const scale = Math.min(gridWidth / sequence.width, gridHeight / sequence.height);
  let density = 0;
  for (const transform of transforms) {
    const c = transform.crop;
    if (
      ![
        transform.x,
        transform.y,
        transform.rotation,
        transform.scaleX,
        transform.scaleY,
        ...Object.values(c),
      ].every(Number.isFinite) ||
      transform.scaleX <= 0 ||
      transform.scaleY <= 0 ||
      !['contain', 'cover'].includes(transform.fit) ||
      Object.values(c).some((v) => v < 0 || v >= 1) ||
      c.left + c.right >= 1 ||
      c.top + c.bottom >= 1
    )
      throw new Error('Invalid source projection transform.');
    const g = geometry(width, height, sequence, transform);
    density = Math.max(density, Math.abs(g.dw / g.sw) * scale, Math.abs(g.dh / g.sh) * scale);
  }
  const requestedAxis = Math.max(1, Math.ceil(Math.max(width, height) * density));
  const axis = Math.min(960, Math.max(width, height), requestedAxis);
  const dimensions = videoRasterDimensions(width, height, 'preview', axis);
  return {
    axis,
    requestedAxis,
    density,
    limited: requestedAxis > axis,
    ...dimensions,
    bytes: dimensions.width * dimensions.height * 4,
  };
}
