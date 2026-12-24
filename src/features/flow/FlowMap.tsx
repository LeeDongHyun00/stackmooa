import { useCallback, useMemo, useRef, useState } from "react";
import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { useRescueFocus } from "../../hooks/useRescueFocus.ts";
import { useSpeech } from "../../i18n/texts.ts";
import { FlowNotes } from "./FlowNotes.tsx";
import { BED, type Box } from "./layout.ts";
import { mapOf, nearOf } from "./map.ts";
import { StoneButton } from "./StoneButton.tsx";
import { useRootLook, useSize } from "./useStage.ts";
import { Water } from "./Water.tsx";
import "./flow.css";

export interface FlowMapProps {
  snapshot: HomeSnapshot;
  /** 카드가 열려 있는 돌 */
  picked: string | null;
  onPick: (target: string) => void;
}

const placeOf = ({ left, top, right, bottom }: Box) => ({ left, top, width: right - left, height: bottom - top });

/** 흐름도(H-2). 돌은 버튼, 물길은 SVG, 흐르는 요청은 캔버스 한 장이다. */
export function FlowMap({ snapshot, picked, onPick }: FlowMapProps) {
  const speech = useSpeech();
  const { t, say, nameOf } = speech;
  const map = useRef<HTMLElement>(null);
  const frame = useRef<HTMLDivElement>(null);
  const size = useSize(frame);
  const { theme, isStill } = useRootLook();
  const { layout, zones, stones, routes, volumes } = useMemo(() => mapOf(snapshot, size.width, size.height, speech), [snapshot, size, speech]);
  const [visited, setVisited] = useState<string | null>(null);
  const [focused, setFocused] = useState<string | null>(null);
  const [hovered, setHovered] = useState<string | null>(null);
  // 마우스가 떠나면 초점이 남아 있는 돌로 돌아간다.
  const shown = stones.find((stone) => stone.id === (hovered ?? focused)) ?? null;
  const focus = useCallback((id: string) => { setVisited(id); setFocused(id); }, []);
  const blur = useCallback(() => setFocused(null), []);
  const near = useMemo(() => nearOf(routes, shown?.id ?? null), [routes, shown?.id]);
  /** 곳의 종류마다 적어 둔 말. 처음 보는 종류에는 없다. */
  const wordOf = (kind: string, about: "node_role" | "node_hint"): string | null => {
    const key = `${about}.${kind}`;
    const text = say({ key });
    return text === key ? null : text;
  };
  const hint = shown && wordOf(shown.kind, "node_hint");
  useRescueFocus(stones.some((stone) => stone.id === visited), () => map.current?.focus());
  const { width, height, isCompact } = layout;
  return (
    <section ref={map} className="flow-map" tabIndex={-1} aria-label={t("ui.flow_map")} data-compact={isCompact}>
      <header className="flow-head">
        <h2 className="flow-title">{t("ui.flow_map")}</h2>
        <p className="flow-hint">{shown && hint !== null ? <><b>{nameOf(shown.id)}</b> {hint}</> : t("ui.flow_hint")}</p>
        <FlowNotes snapshot={snapshot} />
      </header>
      <div ref={frame} className="flow-frame">
        <div className="flow-stage" data-looking={near.size > 0} style={{ width, height }}>
          {zones.map(({ id, box }) => <div key={id} className="flow-zone" style={placeOf(box)} />)}
          {zones.map(({ id, name: [left, top] }) => <span key={id} className="flow-zone-name" style={{ left, top }}>{nameOf(id)}</span>)}
          <svg className="flow-routes" width={width} height={height} aria-hidden="true">
            {/* 점토로 만든 물길. 옆면을 모두 깔고 윗면을 얹어야 길이 모이는 곳이 한 덩어리로 보인다. */}
            <g className="flow-beds">
              {([["side", "rim"], ["rim", "rim"], ["bed", "bed"]] as const).map(([name, part]) => (
                <g key={name} className={`flow-bed-${name}`} strokeWidth={BED[part]}>
                  {routes.map(({ id, d }) => <path key={id} d={d} />)}
                  {routes.flatMap(({ id, caps }) => caps.map(([x, y]) => <circle key={`${id} ${x} ${y}`} cx={x} cy={y} r={BED[part] / 2} />))}
                </g>
              ))}
            </g>
            {routes.map(({ id, d, isAssumed, flow }) => <path key={id} className="flow-route" d={d} data-assumed={isAssumed} data-failing={flow.failing} data-near={near.has(id)} />)}
          </svg>
          {size.width > 0 && <Water width={width} height={height} routes={routes} isStill={isStill} theme={theme} />}
          {stones.map((stone) => <StoneButton key={stone.id} stone={stone} name={nameOf(stone.id)} role={wordOf(stone.kind, "node_role")} isPicked={stone.id === picked} isNear={near.has(stone.id)} onPick={onPick} onFocus={focus} onBlur={blur} onHover={setHovered} />)}
          {volumes.map(({ edge, text, at: [left, top], isFailing }) => <span key={edge} className="flow-volume" data-failing={isFailing} data-near={near.has(edge)} style={{ left, top }} aria-hidden="true">{text}</span>)}
        </div>
      </div>
    </section>
  );
}
