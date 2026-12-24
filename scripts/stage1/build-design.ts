// docs/stage1/design/*.html을 만든다. 파일 하나에 모두 넣어 브라우저에서 바로 열린다(글꼴만 CDN).
// 색의 명암비가 모자라면 쓰지 않고 멈춘다.
//   node build-design.ts

import { readFileSync, writeFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import type { DemoScenario } from "../../docs/stage1/contracts/demo.ts";
import type { MetricSeries, MonitorEvent, TopologyUpdate } from "../../docs/stage1/contracts/ingest.ts";
import { withoutAppTexts } from "./lib/app-texts.ts";
import { loadDemos, loadDesign, readJson, STAGE1 } from "./lib/load.ts";
import { tokenCss, type Tokens } from "./lib/token-css.ts";

const HERE = dirname(fileURLToPath(import.meta.url));
const BUCKET_MS = 300_000;
/** 그래프로 그릴 것이 없는 지표 */
const YES_OR_NO = new Set<string>(["service.healthy", "probe.control_ok", "probe.ok"]);
const FONT_CSS = "https://cdn.jsdelivr.net/npm/wanted-sans@1.0.3/fonts/webfonts/variable/complete/WantedSansVariable.css";

interface Page { name: string; title: string; css: string[]; js: string[]; demos: string[] }
/** 점검 카드의 1분 막대가 쓰는 지표 */
const MINUTE_METRICS = ["http.requests", "http.server_errors", "http.timeouts"];
type Trends = Record<string, Record<string, { unit: string; points: [number, number][] }>>;

const PAGES: Page[] = [
  { name: "index", title: "시안 목록", css: [], js: [], demos: [] },
  { name: "design-system", title: "디자인 시스템", css: ["stage"], js: ["stage"], demos: [] },
  { name: "splash", title: "시작 화면", css: ["stage", "cards"], js: ["stage", "cards"], demos: ["normal"] },
  { name: "home", title: "홈 화면", css: ["stage", "cards"], js: ["stage", "cards"], demos: ["deploy-regression", "duplicate-requests", "open-table", "pause-risk", "traffic-surge", "few-requests", "lost-connection", "normal", "recording"] },
  { name: "check-cards", title: "점검 카드", css: ["cards"], js: ["cards"], demos: ["deploy-regression", "duplicate-requests", "open-table", "pause-risk"] },
];

const design = loadDesign();
const tokens = readJson<Tokens>("design/tokens.json");
const source = (name: string): string => readFileSync(join(HERE, "design", name), "utf8");

// ── 색 검사(WCAG 2.x 명암비) ─────────────────────────────────

function luminance(hex: string): number {
  const [r = 0, g = 0, b = 0] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a: string, b: string): number {
  const [one, two] = [luminance(a), luminance(b)];
  return (Math.max(one, two) + 0.05) / (Math.min(one, two) + 0.05);
}

/** 반투명한 색(#RRGGBBAA)을 바탕 위에 얹은 결과 */
function over(top: string, back: string): string {
  const alpha = top.length > 7 ? parseInt(top.slice(7, 9), 16) / 255 : 1;
  const mix = (i: number): number => Math.round(parseInt(top.slice(i, i + 2), 16) * alpha + parseInt(back.slice(i, i + 2), 16) * (1 - alpha));
  return `#${[1, 3, 5].map((i) => mix(i).toString(16).padStart(2, "0")).join("")}`;
}

/** 흐름도는 색이 겹친다. 중립색 판, 그 위의 묶음 영역과 물길, 그 위의 선과 글자를 겹친 그대로 잰다. */
function stageErrors(theme: "light" | "dark"): string[] {
  const color = tokens.color[theme];
  const least: [string, number][] = [["route", 3], ["water", 3], ["critical", 4.5], ["ink", 4.5], ["ink-soft", 4.5], ["info", 3], ["warning", 3], ["unknown", 3]];
  const backs: [string, string][] = [["board", color["board"]!], ["board+zone", over(color["zone"]!, color["board"]!)], ["bed", color["bed"]!], ["clay", color["clay"]!], ["clay-low", color["clay-low"]!]];
  return backs.flatMap(([name, back]) => least.flatMap(([top, need]) => {
    const ratio = contrast(over(color[top]!, back), back);
    return ratio >= need ? [] : [`${theme}: ${top} / ${name} = ${ratio.toFixed(2)} (필요 ${need})`];
  }));
}

/** 카드의 1분 막대는 글자색을 이만큼 섞어 칠한다(cards.css의 .minutes .all). */
const BAR_ALPHA = "85";

function colorErrors(): string[] {
  const fields = ["calm", "change", "warning", "critical", "unknown"].map((name) => `field-${name}`);
  const cards = ["critical", "warning", "info", "unknown", "ok"];
  const pairs: [string, string, number][] = [
    ...cards.flatMap((name): [string, string, number][] => [["ink", `card-${name}`, 4.5], ["ink-soft", `card-${name}`, 4.5], ["brand", `card-${name}`, 4.5], [name, `card-${name}`, 3], ["critical", `card-${name}`, 3]]),
    ...["ink", "ink-soft"].flatMap((text) => ["surface", "sheet", ...fields].map((back): [string, string, number] => [text, back, 4.5])),
    ["on-brand", "brand", 4.5], ["on-puck", "puck", 3], ["on-puck", "puck-low", 3], ["brand", "surface", 4.5], ["brand", "sheet", 4.5], ["sheet", "ink", 4.5],
    ...["surface", "sheet"].flatMap((back) => ["ok", "info", "warning", "critical", "unknown", "water"].map((mark): [string, string, number] => [mark, back, 3])),
    ...fields.flatMap((back): [string, string, number][] => [["water", back, 3], ["critical", back, 4.5], ["brand", back, 4.5], ...["ok", "info", "warning", "unknown"].map((mark): [string, string, number] => [mark, back, 3])]),
  ];
  const plain = (theme: "light" | "dark"): string[] => pairs.flatMap(([text, back, least]) => {
    const ratio = contrast(tokens.color[theme][text]!, tokens.color[theme][back]!);
    return ratio >= least ? [] : [`${theme}: ${text} / ${back} = ${ratio.toFixed(2)} (필요 ${least})`];
  });
  const bars = (theme: "light" | "dark"): string[] => cards.flatMap((name) => {
    const back = tokens.color[theme][`card-${name}`]!;
    const ratio = contrast(over(tokens.color[theme]["ink"]! + BAR_ALPHA, back), back);
    return ratio >= 3 ? [] : [`${theme}: 막대 / card-${name} = ${ratio.toFixed(2)} (필요 3)`];
  });
  return (["light", "dark"] as const).flatMap((theme) => [...plain(theme), ...bars(theme), ...stageErrors(theme)]);
}

// ── 화면에 넣을 자료 ───────────────────────────────────────────

interface Cell { startMs: number; stepMs: number; value: number }

/** count의 at은 칸의 시작, gauge의 at은 잰 시각이다. */
function cellsOf(series: MetricSeries, counted: boolean): Cell[] {
  const stepMs = series.stepSec * 1000;
  const first = Date.parse(series.start) - (counted ? 0 : stepMs);
  return series.values.flatMap((value, i) => (value === null ? [] : [{ startMs: first + i * stepMs, stepMs, value }]));
}

/** 5분 칸으로 맞추고, 덜 찬 칸은 버린다. */
function fiveMinutes(cells: Cell[], counted: boolean): [number, number][] {
  const buckets = Map.groupBy(cells, (cell) => Math.floor(cell.startMs / BUCKET_MS));
  return [...buckets].filter(([, inside]) => inside.reduce((sum, cell) => sum + cell.stepMs, 0) >= BUCKET_MS).sort(([a], [b]) => a - b).map(([bucket, inside]) => {
    const sum = inside.reduce((total, cell) => total + cell.value, 0);
    return [(bucket + 1) * BUCKET_MS, counted ? sum : Number((sum / inside.length).toFixed(4))];
  });
}

/** 노드 카드의 추세(H-3) */
function trendsOf(series: MetricSeries[]): Trends {
  const shown = new Set<string>(design.registry.items.flatMap((item) => item.card));
  const metrics = design.vocabulary.metrics.filter((metric) => shown.has(metric.name) && !YES_OR_NO.has(metric.name));
  const nodes = [...new Set(series.map((one) => one.target))].filter((id) => !id.includes(">"));
  return Object.fromEntries(nodes.map((target) => [target, Object.fromEntries(metrics.flatMap((metric) => {
    const counted = metric.kind === "count";
    const mine = series.filter((one) => one.target === target && one.metric === metric.name && one.stepSec <= 300 && Object.keys(one.dims ?? {}).length === 0);
    const points = fiveMinutes(mine.flatMap((one) => cellsOf(one, counted)), counted);
    return points.length > 2 ? [[metric.name, { unit: metric.unit, points }]] : [];
  }))]));
}

/** 점검 카드의 막대. 1분 칸 그대로 [칸의 끝, 값]으로 넘긴다. */
function minutesOf(series: MetricSeries[]): Record<string, Record<string, [number, number][]>> {
  const mine = series.filter((one) => one.stepSec === 60 && !one.target.includes(">") && MINUTE_METRICS.includes(one.metric) && Object.keys(one.dims ?? {}).length === 0);
  return Object.fromEntries([...Map.groupBy(mine, (one) => one.target)].map(([target, list]) => [target, Object.fromEntries(
    [...Map.groupBy(list, (one) => one.metric)].map(([metric, parts]) => [metric, [...new Map(parts.flatMap((one) => cellsOf(one, true)).map((cell): [number, number] => [cell.startMs + cell.stepMs, cell.value]))].sort(([a], [b]) => a - b)]),
  )]));
}

function slim(demo: DemoScenario): object {
  const items = demo.steps.flatMap((step) => step.ingest);
  const series = items.filter((item): item is MetricSeries => item.type === "metric");
  return {
    id: demo.id, title: demo.title, durationMs: demo.durationMs,
    topology: items.find((item): item is TopologyUpdate => item.type === "topology"),
    events: items.filter((item): item is MonitorEvent => item.type === "event"),
    trends: trendsOf(series), minutes: minutesOf(series),
    // 시안이 그리는 칸만 넣는다. 앱에만 쓰는 칸이 바뀌어도 시안은 그대로다.
    steps: demo.steps.map(({ atMs, asOf, caption, expected: { headline, flows, states, findings, timeline } }) => ({ atMs, asOf, caption, expected: { headline, flows, states, findings, timeline } })),
  };
}

function pageHtml(page: Page, demos: DemoScenario[], format: string): string {
  const css = ["base", ...page.css, page.name].map((name) => source(`${name}.css`)).join("\n");
  const js = ["logo", "common", ...page.js, page.name].map((name) => source(`${name}.js`)).join("\n");
  const texts = { ko: withoutAppTexts(design.texts.ko), en: withoutAppTexts(design.texts.en) };
  const data = { texts, tokens, demos: page.demos.map((id) => slim(demos.find((demo) => demo.id === id)!)) };
  return `<!doctype html>
<!-- scripts/stage1/build-design.ts가 만든 파일이다. 직접 고치지 않는다. -->
<html lang="ko">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${page.title} | StackMooa 1단계 시안</title>
<link rel="stylesheet" href="${FONT_CSS}">
<style>
${tokenCss(tokens)}
${css}</style>
</head>
<body>
<script type="module">
const DATA = ${JSON.stringify(data).replaceAll("<", "\\u003c")};
${format}
${js}</script>
</body>
</html>
`;
}

function main(): void {
  const errors = colorErrors();
  if (errors.length) {
    console.log(`명암비가 모자란 색 ${errors.length}쌍\n${errors.join("\n")}`);
    process.exitCode = 1;
    return;
  }
  const demos = loadDemos();
  const format = stripTypeScriptTypes(readFileSync(join(HERE, "lib/format.ts"), "utf8")).replaceAll(/^import .*$/gm, "").replaceAll(/^export /gm, "");
  for (const page of PAGES) writeFileSync(join(STAGE1, "design", `${page.name}.html`), pageHtml(page, demos, format).replaceAll(/[ \t]+$/gm, ""));
  console.log(`시안 ${PAGES.length}개를 썼다`);
}

main();
