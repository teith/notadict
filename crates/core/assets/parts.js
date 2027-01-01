// A browser reads a very long page in one go and does nothing else until its end: a slow phone would
// show nothing for many seconds. So such a page comes as text and is written a piece at a time, with a
// moment in between for what is there already to be drawn. See `in_parts` in render.rs.
(page) => {
  const { open, write, close } = document;
  addEventListener('message', (e) => {
    if (e.source === parent && e.data.type === 'there') parent.postMessage({ type: 'here' }, '*');
  });
  let at = 0;
  const next = () => {
    // To draw takes longer the more there is, so the pieces grow.
    // Tags stay whole, and so do letters of two halves.
    const end = page.indexOf('>', at + Math.max(60000, at / 2)) + 1 || page.length;
    write.call(document, page.slice(at, end));
    at = end;
    if (at < page.length) setTimeout(next); else close.call(document);
  };
  // Not before this page has ended itself: it could not be opened anew.
  addEventListener('load', () => setTimeout(() => {
    open.call(document);
    next();
  }));
}
