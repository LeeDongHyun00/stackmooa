import { type ReactNode, useMemo, useState } from "react";
import { DEMO_SERVICE_ID } from "../../docs/stage1/contracts/demo.ts";
import { useLook } from "../hooks/useLook.ts";
import { SpeechContext, speechFor } from "../i18n/texts.ts";
import { Home } from "../screens/Home.tsx";
import { DEMOS, homeOf, stepOf } from "../test/home.ts";
import { standInForRust } from "./rust.ts";
import { CHOICES, readView, stepCount, type View, writeView } from "./view.ts";

function Pick({ label, value, values, onPick }: { label: string; value: string; values: readonly string[]; onPick: (value: string) => void }): ReactNode {
  return <label>{label} <select value={value} onChange={(event) => onPick(event.target.value)}>{values.map((one) => <option key={one}>{one}</option>)}</select></label>;
}

/** 홈이 명령을 부르기 전에, 고른 단계로 답할 준비를 한다. */
function answered(view: View): View {
  standInForRust(stepOf(view.demo, view.step - 1));
  return view;
}

/** 데모의 장면과 단계를 골라 홈을 본다. 개발하는 사람만 보므로 고르는 줄의 말은 번역하지 않는다. */
export function Preview() {
  const [view, setView] = useState(() => answered(readView(location.search)));
  const speech = useMemo(() => speechFor(view.locale), [view.locale]);
  const step = stepOf(view.demo, view.step - 1);
  const snapshot = useMemo(() => homeOf(step), [step]);
  useLook(view);
  const change = (part: Partial<Record<keyof View, string>>): void => {
    const next = readView(writeView({ ...view, ...part } as View));
    history.replaceState(null, "", writeView(next));
    setView(answered(next));
  };
  const steps = Array.from({ length: stepCount(view.demo) }, (_, i) => String(i + 1));
  return (
    <div className="preview">
      <SpeechContext value={speech}><Home key={view.demo} serviceId={DEMO_SERVICE_ID} snapshot={snapshot} /></SpeechContext>
      {view.bar === "on" && (
        <nav className="preview-bar" aria-label="미리보기">
          <Pick label="장면" value={view.demo} values={DEMOS.map((one) => one.id)} onPick={(demo) => change({ demo, step: "1" })} />
          <Pick label="단계" value={String(view.step)} values={steps} onPick={(one) => change({ step: one })} />
          <Pick label="언어" value={view.locale} values={CHOICES.locale} onPick={(locale) => change({ locale })} />
          <Pick label="밝기" value={view.theme} values={CHOICES.theme} onPick={(theme) => change({ theme })} />
          <Pick label="움직임" value={view.motion} values={CHOICES.motion} onPick={(motion) => change({ motion })} />
          <span className="soft">{speech.say(step.caption)}</span>
        </nav>
      )}
    </div>
  );
}
