import { openLink } from "@/lib/links";
import { showFailure } from "@/components/toasts/show";

export function openPage(url: string) {
  openLink(url).catch(showFailure);
}
