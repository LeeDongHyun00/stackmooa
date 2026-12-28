import { Fragment, type ReactNode, useMemo, useState } from "react";
import { DEMO_SERVICE_ID } from "../../docs/stage1/contracts/demo.ts";
import { Button } from "../components/Button.tsx";
import { STATES } from "../features/connect/states.tsx";
import { useLook } from "../hooks/useLook.ts";
import { SpeechContext, speechFor } from "../i18n/texts.ts";
import { Home } from "../screens/Home.tsx";
import { homeOf, stepOf, TESTED } from "../test/home.ts";
import { New, type NewState } from "./New.tsx";
import { Own, type OwnState } from "./Own.tsx";
import { Played } from "./Played.tsx";
import { standInForRust } from "./rust.ts";
import { CHOICES, NEW, OWN, readView, stepCount, type View, writeView } from "./view.ts";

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
  const service = TESTED.find((one) => one.id === view.demo)?.service;
  const snapshot = useMemo(() => homeOf(step), [step]);
  const page = STATES[view.connect];
  useLook(view);
  const change = (part: Partial<Record<keyof View, string>>): void => {
    const next = readView(writeView({ ...view, ...part } as View));
    history.replaceState(null, "", writeView(next));
    setView(answered(next));
  };
  const tools = <Button onPress={() => undefined}>{speech.t("action.settings")}</Button>;
  const steps = Array.from({ length: stepCount(view.demo) }, (_, i) => String(i + 1));
  return (
    <div className="preview">
      <SpeechContext value={speech}>
        {page
          ? <Fragment key={view.connect}>{page({ tools })}</Fragment>
          : NEW.includes(view.connect)
          ? <New key={`${view.connect} ${view.demo} ${view.step}`} state={view.connect as NewState} step={step} name={service ? speech.say(service) : speech.t("demo.service")} />
          : OWN.includes(view.connect)
          ? <Own key={view.connect} state={view.connect as OwnState} step={step} tools={tools} />
          : view.bar === "play"
          ? <Played demo={view.demo} step={view.step - 1} snapshot={snapshot} />
          : <Home key={view.demo} serviceId={DEMO_SERVICE_ID} snapshot={snapshot} name={service && speech.say(service)} />}
      </SpeechContext>
      {view.bar === "on" && (
        <nav className="preview-bar" aria-label="미리보기">
          <Pick label="연결" value={view.connect} values={CHOICES.connect} onPick={(connect) => change({ connect })} />
          <Pick label="장면" value={view.demo} values={TESTED.map((one) => one.id)} onPick={(demo) => change({ demo, step: "1" })} />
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
