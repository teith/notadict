// What libraries use and WebView 80 to 91 does not have.
if (!Array.prototype.at) {
  Array.prototype.at = function (n: number) {
    return this[n < 0 ? this.length + n : n];
  };
}
if (!String.prototype.replaceAll) {
  String.prototype.replaceAll = function (from: string | RegExp, to: any) {
    return typeof from === 'string' ? this.split(from).join(typeof to === 'function' ? to(from) : to) : this.replace(from, to);
  };
}
// Before 76. Backups and favourites are read with it.
if (!Blob.prototype.text) {
  Blob.prototype.text = function () {
    return new Response(this).text();
  };
}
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
