// What the app and its libraries use and older WebViews do not have. Comes before anything else.

/** Adds it where there is none. */
const add = (to: object, name: PropertyKey, value: unknown) => name in to || Object.defineProperty(to, name, { value, writable: true, configurable: true });

/** Android 7 came with version 51. What JavaScript has got from there to version 73, and what the app needs of the rest. */
function before73() {
  const put = (to: object, key: PropertyKey, value: unknown) => Object.defineProperty(to, key, { value, writable: true, enumerable: true, configurable: true });
  add(Object, 'values', (o: any) => Object.keys(o).map((k) => o[k]));
  add(Object, 'entries', (o: any) => Object.keys(o).map((k) => [k, o[k]]));
  add(Object, 'fromEntries', (entries: Iterable<[PropertyKey, unknown]>) => {
    const all = {};
    for (const [key, value] of entries) put(all, key, value);
    return all;
  });
  add(Object, 'getOwnPropertyDescriptors', (o: object) => {
    const all = {};
    for (const key of Reflect.ownKeys(o)) put(all, key, Object.getOwnPropertyDescriptor(o, key));
    return all;
  });

  const array = Array.prototype, { sort } = array;
  const flat = (list: unknown[], depth: number, all: unknown[] = []) => {
    for (const x of list) {
      if (depth >= 1 && Array.isArray(x)) flat(x, depth - 1, all);
      else all.push(x);
    }
    return all;
  };
  add(array, 'values', array[Symbol.iterator]);
  add(array, 'flat', function (this: unknown[], depth = 1) { return flat(this, depth); });
  add(array, 'flatMap', function (this: unknown[], ...to: Parameters<typeof array.map>) { return flat(this.map(...to), 1); });
  // Long lists were sorted without regard to the order of equal ones.
  if (Array.from({ length: 99 }, (_, i) => i).sort(() => 0).some((x, i) => x !== i)) array.sort = function (compare) {
    if (!compare) return sort.call(this);
    const all = this.map((value, at) => ({ value, at }));
    sort.call(all, (a, b) => compare(a.value, b.value) || a.at - b.at);
    all.forEach((x, i) => (this[i] = x.value));
    return this;
  };

  const text = String.prototype as any;
  const missing = (s: string, size: number, by: string) => size > s.length ? by.repeat(size).slice(0, size - s.length) : '';
  add(text, 'padStart', function (this: string, size: number, by = ' ') { return missing(this, size, by) + this; });
  add(text, 'padEnd', function (this: string, size: number, by = ' ') { return this + missing(this, size, by); });
  add(text, 'trimStart', text.trimLeft);
  add(text, 'trimEnd', text.trimRight);

  add(Promise.prototype, 'finally', function (this: Promise<unknown>, f: () => unknown) {
    const after = () => Promise.resolve(f());
    return this.then((value) => after().then(() => value), (e) => after().then(() => { throw e; }));
  });
  add(window, 'queueMicrotask', (f: () => void) => {
    // What it throws goes where all other errors go.
    Promise.resolve().then(f).catch((e) => setTimeout(() => { throw e; }));
  });
  add(window, 'globalThis', window);

  const element = Element.prototype as any;
  const nodes = (list: (Node | string)[]) => {
    const all = document.createDocumentFragment();
    for (const n of list) all.appendChild(n instanceof Node ? n : document.createTextNode(n));
    return all;
  };
  for (const to of [element, DocumentFragment.prototype]) {
    add(to, 'append', function (this: Node, ...list: Node[]) { this.appendChild(nodes(list)); });
    add(to, 'prepend', function (this: Node, ...list: Node[]) { this.insertBefore(nodes(list), this.firstChild); });
  }
  for (const to of [element, CharacterData.prototype]) {
    add(to, 'before', function (this: Node, ...list: Node[]) { this.parentNode?.insertBefore(nodes(list), this); });
    add(to, 'after', function (this: Node, ...list: Node[]) { this.parentNode?.insertBefore(nodes(list), this.nextSibling); });
    add(to, 'replaceWith', function (this: Node, ...list: Node[]) { this.parentNode?.replaceChild(nodes(list), this); });
  }
  add(element, 'scrollTo', function (this: Element, { left = this.scrollLeft, top = this.scrollTop }: ScrollToOptions) {
    this.scrollLeft = left;
    this.scrollTop = top;
  });
  add(element, 'scrollBy', function (this: Element, { left = 0, top = 0 }: ScrollToOptions) {
    this.scrollLeft += left;
    this.scrollTop += top;
  });
  add(element, 'toggleAttribute', function (this: Element, name: string, on = !this.hasAttribute(name)) {
    if (on) this.setAttribute(name, '');
    else this.removeAttribute(name);
    return on;
  });
  add(Event.prototype, 'composedPath', function (this: Event) {
    const path: EventTarget[] = [];
    for (let n = this.target as Node | null; n; n = n.parentNode) path.push(n);
    return [...path, window];
  });
  // Before 58 it tells only how much of an element is seen.
  const seen = IntersectionObserverEntry.prototype;
  if (!('isIntersecting' in seen)) Object.defineProperty(seen, 'isIntersecting', { get(this: IntersectionObserverEntry) { return this.intersectionRatio > 0; } });
  // Svelte asks whether an element is one of them.
  add(window, 'customElements', { get() {} });

  if ('PointerEvent' in window) return;
  // Touches are enough: these systems have no other pointers.
  element.setPointerCapture = () => {};
  const names = { touchstart: 'pointerdown', touchmove: 'pointermove', touchend: 'pointerup', touchcancel: 'pointercancel' };
  for (const name of Object.keys(names) as (keyof typeof names)[]) document.addEventListener(name, (e) => {
    if (e.touches.length > 1) return;
    const { identifier, clientX, clientY } = e.changedTouches[0];
    const pointer = Object.assign(new Event(names[name], { bubbles: true, cancelable: true }), { pointerId: identifier, pointerType: 'touch', isPrimary: true, button: 0, clientX, clientY });
    e.target!.dispatchEvent(pointer);
  }, { passive: true, capture: true });
}
if (!('fromEntries' in Object)) before73();

// Libraries use these, and versions 80 to 91 do not have them.
add(Array.prototype, 'at', function (this: unknown[], n: number) { return this[n < 0 ? this.length + n : n]; });
add(String.prototype, 'replaceAll', function (this: string, from: string | RegExp, to: any) {
  return typeof from === 'string' ? this.split(from).join(typeof to === 'function' ? to(from) : to) : this.replace(from, to);
});
// Before 76. Backups and favourites are read with it.
add(Blob.prototype, 'text', function (this: Blob) { return new Response(this).text(); });
// Before 84 `gap` works in grids only; app.css has margins for that case.
// References that do not hold what they lead to came together with it, and are not measured.
if (!('WeakRef' in window)) {
  const row = document.createElement('div');
  row.style.cssText = 'display:flex;flex-direction:column;row-gap:1px;position:absolute';
  row.append(document.createElement('div'), document.createElement('div'));
  document.body.append(row);
  // On the body, because rules for right-to-left languages look for it inside of [dir=rtl].
  if (row.scrollHeight !== 1) document.body.classList.add('nogap');
  row.remove();
}
