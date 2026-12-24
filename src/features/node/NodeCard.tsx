import { Button } from "../../components/Button.tsx";
import { useSpeech } from "../../i18n/texts.ts";
import { call } from "../../ipc/client.ts";
import { useCommand } from "../lead/useCommand.ts";
import { type CardContent, detailSections, type Section } from "./content.ts";
import { Facts, KnownList } from "./Known.tsx";
import { Problems } from "./Problems.tsx";
import { ago } from "./stamp.ts";
import { StateNow } from "./StateNow.tsx";
import { Trends } from "./Trends.tsx";
import { useDetail } from "./useDetail.ts";
import { Watching } from "./Watching.tsx";
import "./node.css";

function Console({ url }: { url: string }) {
  const { t, say } = useSpeech();
  const { isBusy, error, run } = useCommand();
  return (
    <div>
      <Button isBusy={isBusy} onPress={() => run(() => call("link_open", { url }))}>{t("node_card.console")}</Button>
      {error && <p className="small" role="alert">{say(error.message)}</p>}
    </div>
  );
}

function SectionView({ section }: { section: Section }) {
  const { t } = useSpeech();
  switch (section.type) {
    case "watching": return <Watching section={section} />;
    case "trends": return <Trends section={section} />;
    case "list": return <KnownList section={section} />;
    case "facts": return <Facts section={section} />;
    case "nothing": return <p className="soft">{t("node_card.nothing")}</p>;
    case "console": return <Console url={section.url} />;
  }
}

interface NodeCardProps {
  serviceId: string;
  target: string;
  asOf: string;
  content: Pick<CardContent, "now" | "problems">;
}

/** 돌의 카드의 안쪽(H-3). 먼저 지금 괜찮은지, 그다음 걸린 일, 그 아래에 자세한 값을 보인다. 어디에 담을지는 모른다. */
export function NodeCard({ serviceId, target, asOf, content: { now, problems } }: NodeCardProps) {
  const speech = useSpeech();
  const { t, say } = speech;
  const { detail, receivedAt, error, isRetrying, retry } = useDetail(serviceId, target, asOf);
  const duration = ago(Date.parse(receivedAt), asOf);
  const sections = detail && detailSections(detail, { asOf, receivedAt, isOld: error !== null }, speech);
  return (
    <div className="node-card">
      <StateNow now={now} />
      <Problems problems={problems} />
      {error && (
        <div className="node-failed" role="alert">
          <p>{detail && duration ? t("node_card.old_values", { duration }) : t("node_card.unread_details")}</p>
          <p className="small soft">{say(error.message)}</p>
          <Button isBusy={isRetrying} onPress={retry}>{t("action.retry")}</Button>
        </div>
      )}
      {sections?.map((one) => <SectionView key={one.type === "list" ? one.key : one.type} section={one} />)}
      {!detail && !error && <output className="soft">{t("node_card.loading")}</output>}
    </div>
  );
}
