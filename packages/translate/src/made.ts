import { setupI18n } from "@lingui/core";
import { compileMessageOrThrow } from "@lingui/message-utils/compileMessage";
import { drawnTextOf, type Values } from "./probe/record";

/** What a message makes with the values the launcher has for it right now, `null` when it makes nothing yet. */
export function madeOf(
  text: string,
  language: string,
  values: Values,
): string | null {
  try {
    const made = compileMessageOrThrow(text);
    const i18n = setupI18n({
      locale: language,
      messages: { [language]: { made } },
    });
    return drawnTextOf(i18n._("made", values));
  } catch {
    return null;
  }
}
