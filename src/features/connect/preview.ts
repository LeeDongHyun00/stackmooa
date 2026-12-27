import registry from "../../../docs/stage1/registry/items.json";
import type { PreviewAnswers } from "../../preview/rust.ts";

export const answers: PreviewAnswers = () => ({
  blind_spot_list: () => registry.blindSpots.map(({ id, until }) => ({ id, until, text: { key: `blind.${id}` } })),
});
