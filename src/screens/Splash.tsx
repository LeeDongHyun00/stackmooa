// 시작 화면: 받침돌이 밀려오고 o가 그 위에 얹혀 로고가 된다 → 색이 번지며 로고가 제자리로 간다(07-design.md 5장).
// 확인이 끝나는 대로 넘어간다. 애니메이션을 보여 주려고 더 기다리게 하지 않는다.

import { type RefObject, useEffect, useRef, useState } from "react";
import { WindowControls } from "../components/WindowControls.tsx";
import { Logotype, Symbol } from "../design/Logo.tsx";
import { useSpeech } from "../i18n/texts.ts";

const ROLL = "cubic-bezier(.3, .05, .2, 1)";
const GATHER_MS = 1200;
const NAME = { duration: 420, delay: 900 };
/** 로고가 제자리로 가는 시간과 색이 번지는 시간 */
const LEAVE = { glide: 760, flood: 900 };
/** 두 번째부터는 1초 안에 첫 화면이 다 보여야 한다. 창이 뜨고 설정을 읽는 데 0.4초쯤 든다. */
const LEAVE_SHORT = { glide: 340, flood: 400 };
/** 색은 시작 화면(10) 위로, 로고(12) 아래로 번진다. */
const ABOVE_SPLASH = 11;
type Step = [offset: number, transform: string, opacity: number];
/** 떠오른 o, 받침돌의 순서다. 단위는 심볼의 96칸이다. */
const PILE: Step[][] = [
  [[0, "translate(-86px, -8px) rotate(-200deg)", 0], [0.24, "translate(-86px, -8px) rotate(-200deg)", 0], [0.66, "translate(0, 2.4px) rotate(22deg)", 1], [0.84, "translate(0, -.8px) rotate(-5deg)", 1], [1, "none", 1]],
  [[0, "translate(-84px, 3px) rotate(-10deg)", 0], [0.36, "none", 1], [0.64, "none", 1], [0.72, "translate(0, 1.4px)", 1], [0.88, "none", 1], [1, "none", 1]],
];

interface SplashProps {
  /** 뒤에 있는 화면. 로고가 이 안의 제자리로 간다. */
  behind: RefObject<HTMLElement | null>;
  /** 설정을 읽는 일이 끝났으면(실패도 포함) 참 */
  isReady: boolean;
  /** 두 번째 실행부터는 로고가 제자리로 가는 부분만 보인다. */
  isShort: boolean;
  isStill: boolean;
  onDone: () => void;
}

export function Splash({ behind, isReady, isShort, isStill, onDone }: SplashProps) {
  const { t } = useSpeech();
  const symbol = useRef<SVGSVGElement>(null);
  const name = useRef<SVGSVGElement>(null);
  const [isGathered, setIsGathered] = useState(isShort);
  const canLeave = isReady && (isGathered || isStill);

  useEffect(() => {
    if (isGathered || isStill || !symbol.current || !name.current) return;
    return playAll(gather(symbol.current, name.current), () => setIsGathered(true));
  }, [isGathered, isStill]);

  useEffect(() => {
    if (!canLeave) return;
    const target = behind.current?.querySelector(".appbar .symbol");
    if (isStill || !behind.current || !symbol.current || !target) return onDone();
    return playAll(leave(symbol.current, target, behind.current, isShort ? LEAVE_SHORT : LEAVE), onDone);
  }, [canLeave, isShort, isStill, behind, onDone]);

  return (
    <>
      <div className="splash" data-tauri-drag-region="deep">
        <div className="splash-name"><Logotype isLarge ref={name} /></div>
        <div className="splash-doing">
          <div className="progress" aria-hidden="true"><i data-done={isReady} /></div>
          <output>{t("start.reading")}</output>
        </div>
        {/* 뒤 화면에도 같은 버튼이 있다. 색이 번지면 그 자리부터 뒤 화면의 것이 보인다. 다 번질 때까지는 이것이 눌린다. */}
        <div className="window-corner"><WindowControls /></div>
      </div>
      <div className="splash-symbol"><Symbol isLarge ref={symbol} /></div>
    </>
  );
}

/** 모두 끝나면 onEnd를 부른다. 돌려준 함수는 도중에 거두고 onEnd를 부르지 않는다. */
function playAll(animations: Animation[], onEnd: () => void): () => void {
  let isOn = true;
  Promise.all(animations.map((one) => one.finished)).then(() => { if (isOn) onEnd(); }, () => undefined);
  return () => {
    isOn = false;
    animations.forEach((one) => one.cancel());
  };
}

function gather(symbol: SVGSVGElement, name: SVGSVGElement): Animation[] {
  const pebbles = [...symbol.querySelectorAll("path")].map((pebble, index) => {
    const steps = PILE[index] ?? [];
    return pebble.animate(steps.map(([offset, transform, opacity]) => ({ offset, transform, opacity, easing: ROLL })), { duration: GATHER_MS, fill: "backwards" });
  });
  return [...pebbles, name.animate([{ transform: "translateY(110%)" }, { transform: "none" }], { ...NAME, easing: ROLL, fill: "backwards" })];
}

/** 로고가 앱 머리로 옮겨 가고, 그 자리에서 다음 화면의 색이 번진다. */
function leave(symbol: SVGSVGElement, target: Element, behind: HTMLElement, { glide, flood }: typeof LEAVE): Animation[] {
  const [from, to] = [symbol.getBoundingClientRect(), target.getBoundingClientRect()];
  const spot = `${from.left + from.width / 2}px ${from.top + from.height / 2}px`;
  const landed = `translate(${to.left - from.left}px, ${to.top - from.top}px) scale(${to.width / from.width})`;
  // 끝난 모습을 유지해야 시작 화면이 치워지기 전에 다시 비치지 않는다. 치워질 때 playAll이 거둔다.
  return [
    symbol.animate([{ transform: "none" }, { transform: landed, color: getComputedStyle(target).color }], { duration: glide, easing: ROLL, fill: "forwards" }),
    target.animate([{ opacity: 0 }, { opacity: 0 }], { duration: flood }),
    behind.animate([{ clipPath: `circle(0px at ${spot})`, zIndex: ABOVE_SPLASH }, { clipPath: `circle(${Math.hypot(innerWidth, innerHeight)}px at ${spot})`, zIndex: ABOVE_SPLASH }], { duration: flood, easing: ROLL, fill: "both" }),
  ];
}
