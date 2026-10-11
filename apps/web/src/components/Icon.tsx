import type { CSSProperties } from 'react';
const paths = {
  media: 'M4 5h16v14H4z M4 15l5-5 4 4 3-3 4 4 M15 8h.01',
  audio: 'M9 18V5l10-2v13 M9 18c0 2-5 3-5 0s5-3 5 0 M19 16c0 2-5 3-5 0s5-3 5 0',
  text: 'M4 5h16 M12 5v15 M8 20h8',
  captions: 'M3 5h18v14H3z M10 10H6v4h4 M18 10h-4v4h4',
  transitions: 'M4 5h7v14H4z M13 5h7v14h-7z M8 12h8 M12 9l3 3-3 3',
  effects: 'M12 3l2 6 7 3-7 2-2 7-3-7-6-2 6-3z',
  filters: 'M4 5h16 M7 12h10 M10 19h4 M8 3v4 M16 10v4 M12 17v4',
  play: 'M8 5l11 7-11 7z',
  undo: 'M8 4L3 9l5 5 M3 9h10c6 0 8 10 1 11',
  redo: 'M16 4l5 5-5 5 M21 9H11c-6 0-8 10-1 11',
  film: 'M4 4h16v16H4z M8 4v16 M16 4v16 M4 8h4 M4 16h4 M16 8h4 M16 16h4',
  upload: 'M12 16V3 M7 8l5-5 5 5 M4 15v6h16v-6',
  sliders: 'M5 3v18 M12 3v18 M19 3v18 M2 8h6 M9 16h6 M16 7h6',
  chevron: 'M9 5l7 7-7 7',
  skip: 'M6 5v14 M18 5L8 12l10 7z',
  reset: 'M4 5v6h6 M4 11a8 8 0 1 1 2 7',
  panel: 'M3 4h18v16H3z M15 4v16',
  minus: 'M5 12h14',
  plus: 'M5 12h14 M12 5v14',
} as const;
export type IconName = keyof typeof paths;
export function Icon({
  name,
  size = 18,
  style,
}: {
  name: IconName;
  size?: number;
  style?: CSSProperties;
}) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      style={style}
    >
      <path d={paths[name]} />
    </svg>
  );
}
