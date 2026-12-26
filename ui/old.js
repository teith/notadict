// What WebView 51 to 70 lacks and core-js does not add. Written for them as it is.
(function () {
  var E = Element.prototype;
  function nodes(list) {
    var f = document.createDocumentFragment();
    [].forEach.call(list, function (n) { f.appendChild(n instanceof Node ? n : document.createTextNode(n)); });
    return f;
  }
  if (!E.append) E.append = DocumentFragment.prototype.append = function () { this.appendChild(nodes(arguments)); };
  if (!E.prepend) E.prepend = DocumentFragment.prototype.prepend = function () { this.insertBefore(nodes(arguments), this.firstChild); };
  [Element, Text, Comment].forEach(function (c) {
    var p = c.prototype;
    if (!p.before) p.before = function () { if (this.parentNode) this.parentNode.insertBefore(nodes(arguments), this); };
    if (!p.after) p.after = function () { if (this.parentNode) this.parentNode.insertBefore(nodes(arguments), this.nextSibling); };
  });
  if (!E.replaceWith) [Element, Text, Comment].forEach(function (c) {
    c.prototype.replaceWith = function () { if (this.parentNode) this.parentNode.replaceChild(nodes(arguments), this); };
  });
  if (!E.scrollTo) {
    E.scrollTo = function (o) { if (o.left !== undefined) this.scrollLeft = o.left; if (o.top !== undefined) this.scrollTop = o.top; };
    E.scrollBy = function (o) { this.scrollLeft += o.left || 0; this.scrollTop += o.top || 0; };
  }
  if (!E.toggleAttribute) E.toggleAttribute = function (name, on) {
    if (on === undefined) on = !this.hasAttribute(name);
    if (on) this.setAttribute(name, ''); else this.removeAttribute(name);
    return on;
  };
  if (!Event.prototype.composedPath) Event.prototype.composedPath = function () {
    var path = [];
    for (var n = this.target; n; n = n.parentNode) path.push(n);
    path.push(window);
    return path;
  };
  // Before 58 it tells only how much of an element is seen.
  if (!('isIntersecting' in IntersectionObserverEntry.prototype)) Object.defineProperty(IntersectionObserverEntry.prototype, 'isIntersecting', { get: function () { return this.intersectionRatio > 0; } });
  // Svelte asks whether an element is one of them.
  if (!window.customElements) window.customElements = { get: function () {} };
  if (window.PointerEvent) return;
  // Touches are enough: these systems have no other pointers.
  E.setPointerCapture = function () {};
  var names = { touchstart: 'pointerdown', touchmove: 'pointermove', touchend: 'pointerup', touchcancel: 'pointercancel' };
  Object.keys(names).forEach(function (name) {
    document.addEventListener(name, function (e) {
      if (e.touches.length > 1) return;
      var t = e.changedTouches[0], p = new Event(names[name], { bubbles: true, cancelable: true });
      p.pointerId = t.identifier; p.pointerType = 'touch'; p.isPrimary = true; p.button = 0;
      p.clientX = t.clientX; p.clientY = t.clientY;
      e.target.dispatchEvent(p);
    }, { passive: true, capture: true });
  });
})();
