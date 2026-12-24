import type { ReactNode } from "react";
import { DEMO_SERVICE_ID } from "../../../docs/stage1/contracts/demo.ts";
import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { Button } from "../../components/Button.tsx";
import { useSpeech } from "../../i18n/texts.ts";
import { Home } from "../../screens/Home.tsx";

interface DemoHomeProps {
  snapshot: HomeSnapshot;
  /** The app's own buttons in the header */
  tools: ReactNode;
  notices: ReactNode;
  onStop: () => void;
}

/** The home screen of the demo service. Everything on it comes from Rust. */
export function DemoHome({ snapshot, tools, notices, onStop }: DemoHomeProps) {
  const { t } = useSpeech();
  return <Home serviceId={DEMO_SERVICE_ID} snapshot={snapshot} tools={<><Button onPress={onStop}>{t("play.stop")}</Button>{tools}</>} notices={notices} />;
}
