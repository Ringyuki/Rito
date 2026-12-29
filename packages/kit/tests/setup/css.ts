// happy-dom's `CSS.supports` says yes to any property, Firefox's own among
// them; the kit takes a browser that has those for Firefox. Its `CSS` is made
// anew at each read, so the global is replaced rather than changed.
interface CssNamespace {
  supports(...condition: string[]): boolean;
}
const css = (globalThis as { CSS?: CssNamespace }).CSS;
if (css) {
  const supports = (...condition: string[]): boolean =>
    !condition[0]?.startsWith('-moz-') && css.supports(...condition);
  Object.defineProperty(globalThis, 'CSS', {
    configurable: true,
    writable: true,
    value: Object.create(css, { supports: { value: supports } }) as CssNamespace,
  });
}
