import type { HomeSnapshot } from "../../docs/stage1/contracts/screen.ts";
import { Button } from "../components/Button.tsx";
import { DemoHome } from "../features/demo/DemoHome.tsx";
import type { DemoControl } from "../features/demo/useDemo.ts";
import { useSpeech } from "../i18n/texts.ts";
import { stateOf } from "../test/home.ts";

const nothing = (): void => undefined;
const STANDING: DemoControl = {
  isOpening: false, shown: null, isChanging: false, isLate: false, problem: null, refused: null,
  start: nothing, pick: nothing, control: nothing, forgetRefused: nothing, stop: nothing,
};

/** The screen as the app shows it, with its own buttons and the play bar. The scene stands still. */
export function Played({ demo, step, snapshot }: { demo: string; step: number; snapshot: HomeSnapshot }) {
  const { t } = useSpeech();
  const playhead = { state: stateOf(demo, step, { playing: false }), heardAt: 0 };
  return <DemoHome shown={{ snapshot, playhead }} demo={STANDING} tools={<Button onPress={nothing}>{t("action.settings")}</Button>} notices={null} />;
}
