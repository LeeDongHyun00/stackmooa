import type { TrendView } from "./trendView.ts";

const [WIDTH, HEIGHT, STUB] = [300, 60, 2];

/** 이어서 읽은 칸들의 묶음. 못 읽은 칸을 건너 선을 잇지 않는다. */
function runsOf(values: (number | null)[]): { at: number; values: number[] }[] {
  return values.reduce<{ at: number; values: number[] }[]>((runs, value, i) => {
    if (value === null) return runs;
    const last = runs.at(-1);
    return last && last.at + last.values.length === i ? [...runs.slice(0, -1), { ...last, values: [...last.values, value] }] : [...runs, { at: i, values: [value] }];
  }, []);
}

interface TrendGraphProps {
  values: (number | null)[];
  view: TrendView;
  label: string;
}

/** 값이 움직인 모양. 못 읽은 칸은 옅게 칠하고, 평소는 점선이다. */
export function TrendGraph({ values, view: { shape, top, usual }, label }: TrendGraphProps) {
  const cell = WIDTH / values.length;
  const y = (value: number): number => HEIGHT - (value / top) * (HEIGHT - STUB);
  const gap = Math.min(cell * 0.18, 1.5);
  const line = (run: { at: number; values: number[] }): string =>
    run.values.length === 1
      ? `M${(run.at + 0.2) * cell} ${y(run.values[0]!)}h${cell * 0.6}`
      : `M${run.values.map((value, i) => `${(run.at + i + 0.5) * cell} ${y(value)}`).join("L")}`;
  return (
    <svg className="node-graph" role="img" aria-label={label} viewBox={`0 0 ${WIDTH} ${HEIGHT}`} preserveAspectRatio="none">
      {values.map((value, i) => (value === null ? <rect key={i} className="node-graph-gap" x={i * cell} y={0} width={cell} height={HEIGHT} /> : null))}
      {shape === "bars"
        // 0건이던 칸은 바닥에 얇게 그려, 못 읽은 칸과 가른다.
        ? values.map((value, i) => (value === null ? null : <rect key={i} className="node-graph-bar" x={i * cell + gap} y={Math.min(y(value), HEIGHT - STUB)} width={cell - 2 * gap} height={Math.max(HEIGHT - y(value), STUB)} />))
        : runsOf(values).map((run) => <path key={run.at} className="node-graph-line" d={line(run)} />)}
      {usual !== null && <line className="node-graph-usual" x1={0} x2={WIDTH} y1={y(usual)} y2={y(usual)} />}
    </svg>
  );
}
