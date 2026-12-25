/**
 * Calls `fit` whenever letters of the app have arrived, since widths measured before that are wrong. `ready` alone is not enough: it is
 * fulfilled already when nothing has been asked for yet. Returns the way to stop.
 */
export function whenFontsCome(fit: () => void): () => void {
  // Not every place that draws this has fonts, for example the tests.
  const fonts = document.fonts as FontFaceSet | undefined;
  if (!fonts) return () => undefined;
  let isOn = true;
  void fonts.ready.then(() => { if (isOn) fit(); });
  fonts.addEventListener("loadingdone", fit);
  return () => {
    isOn = false;
    fonts.removeEventListener("loadingdone", fit);
  };
}
