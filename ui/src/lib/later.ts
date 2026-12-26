// What the first frame can do without waits until it is on the screen, and then takes turns
// with whatever the reader does.
const queue: (() => void)[] = [];
let going = false;
let framed = false;
let drawn = false;

/** The app is being put together, and nothing of it is on the screen yet. */
export const early = () => !framed;

/** When there is nothing else to do. Safari cannot tell. */
export const idle: (f: () => void) => void = 'requestIdleCallback' in window ? (f) => requestIdleCallback(() => f(), { timeout: 400 }) : (f) => setTimeout(f, 40);

function next() {
  const work = queue.shift();
  if (!work) return void (going = false);
  idle(next);
  work();
}
function start() {
  if (going || !queue.length) return;
  going = true;
  idle(next);
}
function draw() {
  framed = drawn = true;
  start();
}
requestAnimationFrame(() => {
  framed = true;
  setTimeout(draw);
});
// A window that nobody sees draws no frames.
setTimeout(draw, 1500);

/** Runs pieces of work one by one, in the order they came. */
export function later(work: () => void) {
  queue.push(work);
  if (drawn) start();
}
