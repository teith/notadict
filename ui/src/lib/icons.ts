// What the icons look like: lines 1.8 thick with round ends on a field of 24 by 24. The page gets them as
// shapes, for a reason that outline.ts gives. This module only runs when the app is built.
import { outline } from './outline.ts';

const lines = {
  search: 'M10.5 4a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13ZM15.3 15.3 20 20',
  close: 'M6 6l12 12M18 6 6 18',
  back: 'M15 5l-7 7 7 7',
  forward: 'M9 5l7 7-7 7',
  shuffle: 'M4 7h3c4 0 6 10 10 10h3M17.500 14.500 20 17l-2.500 2.500M4 17h3c1.700 0 3-1.700 4-3.800M13 10.600C14 8.600 15.300 7 17 7h3M17.500 4.500 20 7l-2.500 2.500',
  undo: 'M9 5 4.500 9.500 9 14M5 9.500h9a5 5 0 0 1 0 10h-3',
  refresh: 'M18.500 9.500A7 7 0 1 0 19 13M19 5v4.700h-4.700',
  redo: 'M15 5l4.500 4.500L15 14M19 9.500h-9a5 5 0 0 0 0 10h3',
  down: 'M6 9l6 6 6-6',
  up: 'M6 15l6-6 6 6',
  top: 'M6 5h12M6 16l6-6 6 6M12 10v10',
  bottom: 'M6 19h12M6 8l6 6 6-6M12 14V4',
  chart: 'M4 20h16M7 16v-5M12 16V5M17 16V9',
  note: 'M6 4h12v11l-5 5H6ZM13 20v-5h5M9 8.500h6M9 12h4',
  grid: 'M5 5h5v5H5ZM14 5h5v5h-5ZM5 14h5v5H5ZM14 14h5v5h-5Z',
  list: 'M5 7h14M7.500 12h9M10 17h4',
  contents: 'M9 6.500h11M9 12h11M9 17.500h11M4.500 6.500v.01M4.500 12v.01M4.500 17.500v.01',
  family: 'M12 4a2.200 2.200 0 1 0 0 4.400 2.200 2.200 0 0 0 0-4.400ZM6 15.600a2.200 2.200 0 1 0 0 4.400 2.200 2.200 0 0 0 0-4.400ZM18 15.600a2.200 2.200 0 1 0 0 4.400 2.200 2.200 0 0 0 0-4.400ZM12 8.400V12M6 15.600V14a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v1.600',
  words: 'M4 5h16v14H4ZM12 5v14M7 9h2M7 12h2M7 15h2',
  find: 'M5 5h14M5 10h5M5 15h4M14.500 10a4 4 0 1 0 0 8 4 4 0 0 0 0-8ZM17.500 17l2.500 2.500',
  nextDict: 'M12 4v10M6.500 9l5.500 5.500L17.500 9M6 19h12',
  prevDict: 'M12 20V10M6.500 15 12 9.500l5.500 5.500M6 5h12',
  cards: 'M8 8h11v11H8ZM5 15V5h10',
  phone: 'M7 3.500h10v17H7ZM12 7.500v6M9 10.500h6M11 17.500h2',
  lock: 'M7 11h10v8H7ZM9 11V8.500a3 3 0 0 1 6 0V11',
  help: 'M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16ZM9.700 9.700a2.300 2.300 0 1 1 3.500 2c-.8.500-1.200.9-1.200 1.800M12 16v.01',
  more: 'M12 4.7a.8.8 0 1 0 0 1.600.8.8 0 0 0 0-1.600ZM12 11.2a.8.8 0 1 0 0 1.600.8.8 0 0 0 0-1.600ZM12 17.7a.8.8 0 1 0 0 1.600.8.8 0 0 0 0-1.600Z',
  touch: 'M9 12V5.500a1.500 1.500 0 0 1 3 0V11l5.200 1.200a2 2 0 0 1 1.500 2.300L18 20h-7.500L5.800 14.500a1.400 1.400 0 0 1 2-2L9 13.500',
  bars: 'M5 4h14v16H5ZM5 8.500h14M5 15.500h14',
  keyboard: 'M4 6.500h16a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1v-9a1 1 0 0 1 1-1ZM7 10v.01M10.300 10v.01M13.700 10v.01M17 10v.01M8 14h8',
  paste: 'M9 5H6.500A1.500 1.500 0 0 0 5 6.500v12A1.500 1.500 0 0 0 6.500 20h11a1.500 1.500 0 0 0 1.500-1.500v-12A1.500 1.500 0 0 0 17.500 5H15M9 3.500h6v3H9Z',
  copy: 'M9 9h10v11H9ZM15 9V4H5v11h4',
  picture: 'M4 5h16v14H4ZM4 16l4.500-4.500 4 4 2.500-2.500 5 5M15.500 8.500v.010',
  clock: 'M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16ZM12 8v4.500l3 1.800',
  gear: 'M4 7h9M17 7h3M4 17h3M11 17h9M13 4.500h4v5h-4ZM7 14.500h4v5H7Z',
  smaller: 'M4 18 9 6l5 12M5.800 14h6.400M16 11h5',
  bigger: 'M4 18 9 6l5 12M5.800 14h6.400M16 11h5M18.500 8.500v5',
  swap: 'M4 9h15M15 5l4 4-4 4M20 16H5M9 12l-4 4 4 4',
  expand: 'M14 5h5v5M19 5l-7 7M10 6H5.500v12.500H18V14',
  folder: 'M4 6h5l2 2.500h9V19H4Z',
  speak: 'M4 9.5v5h3.5L12 18.5v-13L7.5 9.500ZM15.500 9a4 4 0 0 1 0 6M18 6.500a8 8 0 0 1 0 11',
  theme: 'M20 14.500A8.500 8.500 0 0 1 9.500 4a8.500 8.500 0 1 0 10.500 10.500Z',
  books: 'M5 4h4v16H5ZM9 4h4v16H9ZM14.200 5l3.800-1 3 15-3.800 1Z',
  drag: 'M5 9h14M5 15h14',
  plus: 'M12 5v14M5 12h14',
  check: 'M5 12.500 10 17.500 19 7.500',
  checkAll: 'M2.500 12.500 7 17 15.500 7.500M11.500 16l1 1 9-9.500',
  star: 'M12 4l2.500 5.200 5.700.8-4.100 4 1 5.700-5.100-2.700-5.100 2.700 1-5.700-4.100-4 5.700-.8Z',
  pencil: 'M5 19l1-4L16 5l3 3L9 18ZM14 7l3 3',
  only: 'M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16ZM12 9.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5Z',
  show: 'M3 12c2-4 5.300-6 9-6s7 2 9 6c-2 4-5.300 6-9 6s-7-2-9-6ZM12 9.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5Z',
  hide: 'M3 12c2-4 5.300-6 9-6s7 2 9 6c-2 4-5.300 6-9 6s-7-2-9-6ZM5 19 19 5',
  globe: 'M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16ZM4 12h16M12 4c-5 5-5 11 0 16M12 4c5 5 5 11 0 16',
  share: 'M12 15V4M8 7.500 12 4l4 3.500M6 11.500V20h12v-8.500',
  trash: 'M5 7h14M10 7V4.500h4V7M7 7l1 13h8l1-13',
};
const shapes = Object.fromEntries(Object.entries(lines).map(([name, path]) => [name, outline(path, 1.8)])) as Record<keyof typeof lines, string>;

export const icons = {
  ...shapes,
  /** The same as the star, but for the hole in it. */
  starred: shapes.star.slice(0, shapes.star.lastIndexOf('M')),
  check: outline('M5 12.5 10 17.5 19 7.5', 2.4),
};
export type IconName = keyof typeof icons;

/** The strip that a popup is held by, 36 by 10. Its arrow points away from the edge that the window stands at. */
export const grips = { top: outline('M4 3l14 4 14-4', 4), bottom: outline('M4 7l14-4 14 4', 4) };
