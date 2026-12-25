// What stands on a road: one small sign for request and answer. It lies along the road, the request on the far side.

/** lasting: open for as long as someone listens. unknown: nobody knows whether anything travels here. */
export type SignKind = "ok" | "failing" | "slow" | "lasting" | "unknown";
export interface Stroke { d: string; role: "go" | "back" | "back wait" | "back cross" | "ask" }

const HEAD = 4.6;
/** Half the distance between request and answer */
export const LANE = 5.4;
export const TURN = 6;

const f = (value: number): string => value.toFixed(1);

/** Out, round, home: one line, so that nobody takes the answer for a second trip. */
function loop(length: number, kind: "ok" | "failing" | "slow"): Stroke[] {
  const [a, b] = [-length / 2, length / 2 - TURN];
  const middle = (a + b) / 2;
  const request: Stroke[] = [{ role: "go", d: `M${f(a)} ${-LANE}H${f(b)}` }, { role: "go", d: `M${f(b - 9 - HEAD)} ${f(-LANE - HEAD)}L${f(b - 9)} ${-LANE}L${f(b - 9 - HEAD)} ${f(-LANE + HEAD)}` }];
  const home = `M${f(b)} ${-LANE}A${LANE} ${LANE} 0 0 1 ${f(b)} ${LANE}`;
  const head: Stroke = { role: "back", d: `M${f(a + HEAD + 0.6)} ${f(LANE - HEAD)}L${f(a)} ${LANE}L${f(a + HEAD + 0.6)} ${f(LANE + HEAD)}` };
  if (kind === "failing") return [...request, { role: "back", d: `${home}H${f(middle + 8)}M${f(middle - 6)} ${LANE}H${f(a)}` }, head, { role: "back cross", d: `M${f(middle - 3.6)} ${f(LANE - 4.4)}l9 8.8m0 -8.8l-9 8.8` }];
  return [...request, { role: kind === "slow" ? "back wait" : "back", d: `${home}H${f(a)}` }, head];
}

/** An open line: both sides may speak at any time. */
function lasting(length: number): Stroke[] {
  const [a, b, h] = [-length / 2, length / 2, 5];
  return [{ role: "go", d: `M${f(a)} 0H${f(b)}` }, { role: "go", d: `M${f(b - h)} ${-h}L${f(b)} 0L${f(b - h)} ${h}M${f(a + h)} ${-h}L${f(a)} 0L${f(a + h)} ${h}` }];
}

const ASKING: Stroke[] = [{ role: "ask", d: "M-3.6 -3.2a3.7 3.7 0 1 1 5.6 3.2c-1.4 .9 -2 1.5 -2 2.9M0 6.6v.1" }];

export function signShapes(kind: SignKind, length: number): Stroke[] {
  if (kind === "unknown") return ASKING;
  return kind === "lasting" ? lasting(length) : loop(length, kind);
}

/** On these something travels, so a dot moves along them. */
export const isMoving = (kind: SignKind | null): kind is "ok" | "failing" | "slow" | "lasting" => kind !== null && kind !== "unknown";
