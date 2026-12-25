import type { PreviewAnswers } from "../../preview/rust.ts";
import { SCENES } from "../../test/home.ts";

export const answers: PreviewAnswers = () => ({ demo_list: () => SCENES });
