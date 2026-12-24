import type { ReactNode } from "react";
import { DEMO_SERVICE_ID } from "../../../docs/stage1/contracts/demo.ts";
import { Button } from "../../components/Button.tsx";
import { useHome } from "../../hooks/useHome.ts";
import { useRescueFocus } from "../../hooks/useRescueFocus.ts";
import { useSpeech } from "../../i18n/texts.ts";
import { Frame } from "../../screens/Frame.tsx";
import { Home } from "../../screens/Home.tsx";

interface DemoHomeProps {
  /** The app's own buttons in the header */
  tools: ReactNode;
  notices: ReactNode;
  onStop: () => void;
  focusMain: () => void;
}

/** The home screen of the demo service. Everything on it comes from Rust. */
export function DemoHome({ tools, notices, onStop, focusMain }: DemoHomeProps) {
  const { t, say } = useSpeech();
  const { snapshot, error } = useHome(DEMO_SERVICE_ID);
  // The button that opened the demo is gone, so the keyboard needs a new place to go on from.
  useRescueFocus(snapshot === null && error === null, focusMain);
  const allTools = <><Button onPress={onStop}>{t("play.stop")}</Button>{tools}</>;
  if (snapshot) return <Home serviceId={DEMO_SERVICE_ID} snapshot={snapshot} tools={allTools} notices={notices} />;
  return (
    <Frame tone="unknown" headline={error ? say(error.message) : t("play.opening")} detail="" tools={<div className="home-tools">{allTools}</div>}>
      <div className="notices" aria-live="polite">{notices}</div>
    </Frame>
  );
}
