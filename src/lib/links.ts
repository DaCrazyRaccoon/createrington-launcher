import { invoke } from "./invoke";
import { showFailure } from "./toasts";

export function openPage(url: string) {
  invoke<void>("link_open", { url }).catch(showFailure);
}
