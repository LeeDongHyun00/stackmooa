// Runs inside the page: what is cut, what overlaps, what is hidden. Must not use anything from outside the function.

export function measure(): string[] {
  const AIR = 8;
  const faults: string[] = [];
  const all = (selector: string, root: ParentNode = document): HTMLElement[] => [...root.querySelectorAll<HTMLElement>(selector)];
  const isSeen = (one: Element): boolean => {
    const box = one.getBoundingClientRect();
    return box.width > 0.5 && box.height > 0.5 && getComputedStyle(one).visibility !== "hidden" && !one.closest(".for-ears");
  };
  const nameOf = (one: Element): string => `${one.className || one.tagName} "${(one.textContent ?? "").trim().slice(0, 40)}"`;
  interface Box { left: number; top: number; right: number; bottom: number }
  const meets = (a: Box, b: Box, slack = 1): boolean => a.left < b.right - slack && b.left < a.right - slack && a.top < b.bottom - slack && b.top < a.bottom - slack;
  const frame = document.querySelector(".home-frame")!.getBoundingClientRect();
  const isScrolling = getComputedStyle(document.querySelector(".home-frame")!).overflowY === "auto";

  /** The boxes of the letters themselves */
  const lettersOf = (root: Element): { box: Box; of: Element }[] => {
    const found: { box: Box; of: Element }[] = [];
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    while (walker.nextNode()) {
      const node = walker.currentNode;
      if (!node.textContent?.trim() || !node.parentElement || !isSeen(node.parentElement)) continue;
      const range = document.createRange();
      range.selectNodeContents(node);
      // A line is higher than its letters. What meets is only what can be seen to meet.
      const parent = node.parentElement;
      const cut = parent.closest<HTMLElement>(".event > span, code, .subject-names")?.getBoundingClientRect().right ?? Infinity;
      for (const { left, right, top, bottom } of range.getClientRects()) found.push({ of: parent, box: { left, right: Math.min(right, cut), top: top + (bottom - top) * 0.18, bottom: bottom - (bottom - top) * 0.18 } });
    }
    return found;
  };

  const parts: [string, Element | null][] = [["header", document.querySelector(".appbar")], ["answer", document.querySelector(".band")], ["today", document.querySelector(".strip")]];
  for (const [name, part] of parts) {
    if (!part) { faults.push(`${name} is missing`); continue; }
    const room = part.getBoundingClientRect();
    const letters = lettersOf(part).filter(({ of }) => !of.closest("[data-hidden='true']"));
    letters.forEach(({ box, of }, i) => {
      if (box.left < room.left - 1 || box.right > room.right + 1 || box.top < room.top - 1 || box.bottom > room.bottom + 1) faults.push(`${name}: ${nameOf(of)} is cut`);
      const other = letters.slice(i + 1).find((one) => one.of !== of && meets(one.box, box));
      if (other) faults.push(`${name}: ${nameOf(of)} lies on ${nameOf(other.of)}`);
    });
    for (const one of all("*", part)) {
      if (isSeen(one) && !one.closest("[data-hidden='true']") && getComputedStyle(one).textOverflow === "ellipsis" && one.scrollWidth > one.clientWidth + 1 && !one.closest(".event") && !one.matches("code, .subject-names")) faults.push(`${name}: ${nameOf(one)} is shortened`);
    }
    const buttons = all("button", part).filter((one) => isSeen(one) && one.dataset["hidden"] !== "true");
    buttons.forEach((one, i) => {
      const box = one.getBoundingClientRect();
      if (box.left < room.left - 1 || box.right > room.right + 1 || box.top < room.top - 1 || box.bottom > room.bottom + 1) faults.push(`${name}: the button ${nameOf(one)} is cut`);
      for (const other of buttons.slice(i + 1)) if (meets(box, other.getBoundingClientRect())) faults.push(`${name}: the button ${nameOf(one)} lies on ${nameOf(other)}`);
    });
  }

  // The answer's last line and its buttons
  const actions = document.querySelector(".answer .answer-actions");
  if (actions) {
    const top = Math.min(...all("button", actions).filter(isSeen).map((one) => one.getBoundingClientRect().top));
    const lines = lettersOf(document.querySelector(".answer-what")!).filter(({ of }) => !of.closest(".answer-actions"));
    const last = Math.max(...lines.map(({ box }) => box.bottom));
    if (lines.length > 0 && top - last < AIR) faults.push(`answer: only ${Math.round(top - last)} px between the last line and the buttons`);
  }

  // Today: the newest event stands there, and what is hidden is counted
  const events = all(".event");
  if (events.length > 0) {
    if (events[0]!.dataset["hidden"] === "true") faults.push("today: the newest event is hidden");
    const rest = document.querySelector<HTMLElement>(".rest");
    if (events.some((one) => one.dataset["hidden"] === "true") && (!rest || rest.dataset["hidden"] === "true")) faults.push("today: hidden events are not counted");
  }

  // The map
  const words = all(".road-label, .flow-name, .flow-group");
  const stage = document.querySelector(".flow-map")?.getBoundingClientRect();
  words.forEach((one, i) => {
    const box = one.getBoundingClientRect();
    if (stage && (box.left < stage.left - 1 || box.right > stage.right + 1 || box.top < stage.top - 1 || box.bottom > stage.bottom + 1)) faults.push(`map: ${nameOf(one)} leaves the map`);
    for (const other of words.slice(i + 1)) if (meets(box, other.getBoundingClientRect(), 2)) faults.push(`map: ${nameOf(one)} lies on ${nameOf(other)}`);
    // A photo has wide empty edges. The thing in it, by the frame of clay.ts: 1.84 units wide and 1.72 high, on the middle of its plate.
    if (one.matches(".road-label")) for (const photo of all("img.clay")) {
      const { left, top, width, height } = photo.getBoundingClientRect();
      const unit = height / 3.4;
      const [x, y] = [left + width / 2 - 0.3 * unit, top + height / 2 + 0.52 * unit];
      if (meets(box, { left: x - 0.92 * unit, right: x + 0.92 * unit, top: y - 1.72 * unit, bottom: y })) faults.push(`map: ${nameOf(one)} lies on a thing`);
    }
    for (const inner of all("span", one)) if (inner.scrollWidth > inner.clientWidth + 1 && inner.clientWidth > 0) faults.push(`map: ${nameOf(one)} is shortened`);
  });

  // Bars to scroll with are only for a map that is larger than its room, not for the shadow of a thing at its edge.
  const map = document.querySelector<HTMLElement>(".flow-map");
  const room = map?.parentElement;
  if (map && room && (room.scrollWidth > Math.max(map.offsetWidth, room.clientWidth) + 1 || room.scrollHeight > Math.max(map.offsetHeight, room.clientHeight) + 1)) faults.push("map: something sticks out of it");

  // What is opened: over the last line lies nothing
  const sheet = document.querySelector<HTMLElement>(".sheet");
  const scroll = document.querySelector<HTMLElement>(".sheet-scroll");
  if (sheet && scroll) {
    const isMore = scroll.scrollHeight - scroll.scrollTop - scroll.clientHeight > 1;
    if ((sheet.dataset["more"] === "true") !== isMore) faults.push(`sheet: ${isMore ? "nothing says that more follows" : "it fades although nothing follows"}`);
    if (scroll.scrollWidth > scroll.clientWidth + 1) faults.push("sheet: it is wider than its place");
    for (const { box, of } of lettersOf(scroll)) if (box.right > scroll.getBoundingClientRect().right + 1) faults.push(`sheet: ${nameOf(of)} is cut`);
    // A word that is broken letter by letter
    for (const one of all("span, b, strong", scroll)) if (isSeen(one) && one.children.length === 0 && (one.textContent ?? "").length > 3 && one.getBoundingClientRect().width < 24) faults.push(`sheet: ${nameOf(one)} has no room`);
  }
  if (!isScrolling && document.querySelector(".home")!.getBoundingClientRect().height - frame.height > 1) faults.push("the frame does not fill the window");
  if (document.documentElement.scrollWidth > innerWidth + 1) faults.push("the page is wider than the window");
  return [...new Set(faults)];
}
