// The answer takes the largest letters that fit, and gives way in a fixed order. Nothing disappears without the button that leads to it.

import { type RefObject, useLayoutEffect } from "react";

const SIZES = [1, 0.88, 0.76, 0.68, 0.6];
const TWO_LINES = 0.68;
/** What goes first, in the order of the CSS: the chart beside others, what still works, what may not work */
const STEPS = 3;
const AIR = 6;

const lineCount = (element: HTMLElement): number => Math.round(element.getBoundingClientRect().height / Number.parseFloat(getComputedStyle(element).lineHeight));

/** Titles take one line where any of the sizes allows it, and two otherwise. No word is cut. */
function fitTitle(title: HTMLElement): void {
  const words = title.querySelector("span") ?? title;
  title.style.fontSize = "";
  const full = Number.parseFloat(getComputedStyle(title).fontSize);
  if (!full) return;
  for (const part of SIZES) {
    title.style.fontSize = `${Math.round(full * part)}px`;
    if (lineCount(words) <= 1) return;
  }
  title.style.fontSize = `${Math.round(full * TWO_LINES)}px`;
}

/** What gave way may have left room for a larger title, so it is fitted again after every step. */
function giveWay(band: HTMLElement): void {
  const title = band.querySelector<HTMLElement>("h1");
  const give = (step: number): void => {
    band.dataset["given"] = String(step);
    if (title) fitTitle(title);
  };
  const last = band.querySelector<HTMLElement>(".answer-actions");
  const isTooHigh = (): boolean => last !== null && last.getBoundingClientRect().bottom > band.getBoundingClientRect().bottom - AIR;
  give(0);
  for (let step = 1; step <= STEPS && isTooHigh(); step++) give(step);
}

/** Runs after every change of the words, the size or the language, before anything is painted. */
export function useFit(band: RefObject<HTMLElement | null>, ...changes: unknown[]): void {
  useLayoutEffect(() => {
    const element = band.current;
    if (!element) return undefined;
    const fit = (): void => giveWay(element);
    fit();
    // The chart comes a moment later than the words, and takes room from them.
    const watch = new ResizeObserver(fit);
    const numbers = element.querySelector(".numbers");
    if (numbers) watch.observe(numbers);
    let isOn = true;
    // The letters of the app may come after the first picture. The old ones were narrower.
    void document.fonts?.ready.then(() => { if (isOn) fit(); });
    return () => {
      isOn = false;
      watch.disconnect();
    };
    // oxlint-disable-next-line react/exhaustive-deps
  }, changes);
}
