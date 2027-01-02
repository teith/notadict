/** A table for a spreadsheet, the names of its columns first. */
export type Cell = string | number | undefined;
const cell = (x: Cell) => (typeof x === 'string' ? `"${x.replace(/"/g, '""')}"` : x ?? '');
export const csv = (columns: string[], rows: Cell[][]) => [columns, ...rows.map((r) => r.map(cell))].map((r) => r.join(',')).join('\n') + '\n';
