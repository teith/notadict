/**
 * For `{@attach}`: tells how much height an element takes, margins included, now and whenever
 * that changes. `when` is what else may change it: it is measured at once then.
 */
export const tall = (tell: (height: number) => void, ...when: unknown[]) => (el: HTMLElement) => {
  void when;
  const look = () => {
    const { marginTop, marginBottom } = getComputedStyle(el);
    tell(Math.ceil(el.getBoundingClientRect().height + parseFloat(marginTop) + parseFloat(marginBottom)));
  };
  look();
  // It came with WebView 64.
  if (!window.ResizeObserver) {
    const again = setInterval(look, 400);
    return () => clearInterval(again);
  }
  const seen = new ResizeObserver(look);
  seen.observe(el);
  return () => seen.disconnect();
};
