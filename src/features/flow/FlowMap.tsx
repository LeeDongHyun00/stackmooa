import { useMemo, useRef, useState } from "react";
import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { useRescueFocus } from "../../hooks/useRescueFocus.ts";
import { useSpeech } from "../../i18n/texts.ts";
import { FlowNotes } from "./FlowNotes.tsx";
import { BED, type Box } from "./layout.ts";
import { mapOf } from "./map.ts";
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
  const { t, nameOf } = speech;
  const map = useRef<HTMLElement>(null);
  const frame = useRef<HTMLDivElement>(null);
  const size = useSize(frame);
  const { theme, isStill } = useRootLook();
  const { layout, zones, stones, routes, volumes } = useMemo(() => mapOf(snapshot, size.width, size.height, speech), [snapshot, size, speech]);
  const [visited, setVisited] = useState<string | null>(null);
  useRescueFocus(stones.some((stone) => stone.id === visited), () => map.current?.focus());
  const { width, height, isCompact } = layout;
  return (
    <section ref={map} className="flow-map" tabIndex={-1} aria-label={t("flow.map")} data-compact={isCompact}>
      <FlowNotes snapshot={snapshot} />
      <div ref={frame} className="flow-frame">
        <div className="flow-stage" style={{ width, height }}>
          {zones.map(({ id, box }) => <div key={id} className="flow-zone" style={placeOf(box)} />)}
          {zones.map(({ id, name: [left, top] }) => <span key={id} className="flow-zone-name" style={{ left, top }}>{nameOf(id)}</span>)}
          <svg className="flow-routes" width={width} height={height} aria-hidden="true">
            {/* 바닥은 한 묶음으로 옅게 한다. 하나씩 옅게 하면 겹친 곳이 진해진다. */}
            <g className="flow-beds">
              {(["rim", "bed"] as const).map((part) => (
                <g key={part} className={`flow-${part}`} strokeWidth={BED[part]}>
                  {routes.map(({ id, d }) => <path key={id} d={d} />)}
                  {routes.flatMap(({ id, caps }) => caps.map(([x, y]) => <circle key={`${id} ${x} ${y}`} cx={x} cy={y} r={BED[part] / 2} />))}
                </g>
              ))}
            </g>
            {routes.map(({ id, d, isAssumed, flow }) => <path key={id} className="flow-route" d={d} data-assumed={isAssumed} data-failing={flow.failing} />)}
          </svg>
          {size.width > 0 && <Water width={width} height={height} routes={routes} isStill={isStill} theme={theme} />}
          {stones.map((stone) => <StoneButton key={stone.id} stone={stone} name={nameOf(stone.id)} isPicked={stone.id === picked} onPick={onPick} onFocus={setVisited} />)}
          {volumes.map(({ edge, text, at: [left, top], isFailing }) => <span key={edge} className="flow-volume" data-failing={isFailing} style={{ left, top }} aria-hidden="true">{text}</span>)}
        </div>
      </div>
    </section>
  );
}
