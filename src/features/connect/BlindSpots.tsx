import { useEffect, useState } from "react";
import type { AppError, BlindSpot } from "../../../docs/stage1/contracts/ipc.ts";
import { Drawer } from "../../components/Drawer.tsx";
import { useSpeech } from "../../i18n/texts.ts";
import { call, toAppError } from "../../ipc/client.ts";

/** What can go wrong without the app noticing (C-10) */
export function BlindSpots({ onClose }: { onClose: () => void }) {
  const { t, say } = useSpeech();
  const [spots, setSpots] = useState<BlindSpot[]>([]);
  const [error, setError] = useState<AppError | null>(null);
  useEffect(() => {
    let isOn = true;
    call("blind_spot_list", {}).then((all) => { if (isOn) setSpots(all); }, (why: unknown) => { if (isOn) setError(toAppError(why)); });
    return () => { isOn = false; };
  }, []);
  return (
    <Drawer title={t("connect.blind.open")} onClose={onClose}>
      <p>{t("connect.blind.intro")}</p>
      {error && <p className="connect-missing" role="alert">{say(error.message)}</p>}
      <ul className="connect-spots">{spots.map((one) => <li key={one.id}>{say(one.text)}</li>)}</ul>
    </Drawer>
  );
}
