import { i18n } from "@lingui/core";
import { t } from "@lingui/core/macro";
import {
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Switch,
} from "@createrington/ui";
import { RotateCcw } from "lucide-react";
import { useSettings } from "@/pages/settings/hooks/use-settings";
import type { SettingsValues } from "@/lib/settings-form";
import { OverriddenRow } from "@/pages/settings/components/overridden-row";
import { problemOf } from "@/lib/draft";
import { sizePatchOf } from "@/lib/game-form";
import {
  GAMES_OWN_SIZE,
  isGamesOwnSize,
  parseSize,
  sizeHintOf,
  sizeText,
  WHILE_PLAYING,
} from "@/lib/game-window";
import { ownersOf, switchText } from "@/lib/settings";
import { SETTINGS } from "@/lib/settings-search";
import { Select } from "@/components/ui/select";
import { WindowSizeFields } from "@/components/window-size-fields";
import { Blocked } from "@/components/ui/blocked";
import { Hint } from "@/components/ui/hint";
import { IconButton } from "@/components/ui/icon-button";
import { SettingRow, SettingsSection } from "@/components/ui/setting-rows";

const ROWS = SETTINGS.game;

function SizeRow() {
  const { form, overrides, playing } = useSettings();
  const { draft } = form;
  const values = draft.values;
  const problem = problemOf(draft.refusal, "windowWidth");
  if (!values) return null;
  const size = parseSize(values.windowWidth, values.windowHeight);
  const own = size === null || !isGamesOwnSize(size);
  const reset = t({
    message: "Reset",
    comment: "Button: puts the window size back to the game's own",
  });

  return (
    <OverriddenRow
      setting={ROWS.windowSize}
      hint={problem ?? sizeHintOf(values.fullscreen)}
      problem={problem !== null}
      owners={ownersOf(overrides?.windowSize, sizeText)}
    >
      <div className="flex items-center gap-2">
        <WindowSizeFields
          width={values.windowWidth}
          height={values.windowHeight}
          disabled={playing}
          problem={problem !== null}
          onChange={(side, value) =>
            draft.change(sizePatchOf(values, side, value))
          }
        />
        <Hint text={reset} side="top">
          <IconButton
            label={reset}
            className="size-8"
            disabled={playing || !own}
            onClick={() =>
              draft.change({
                windowWidth: String(GAMES_OWN_SIZE.width),
                windowHeight: String(GAMES_OWN_SIZE.height),
              })
            }
          >
            <RotateCcw />
          </IconButton>
        </Hint>
      </div>
    </OverriddenRow>
  );
}

export function WindowRows() {
  const { form, overrides, playing } = useSettings();
  const { draft } = form;
  const values = draft.values;
  if (!values) return null;
  const change = (patch: Partial<SettingsValues>) => draft.change(patch);
  const minimised = values.whilePlaying === "minimised";

  return (
    <>
      <SettingsSection title={t`Window`}>
        <SizeRow />
        <OverriddenRow
          setting={ROWS.fullscreen}
          owners={ownersOf(overrides?.fullscreen, switchText)}
          control={
            <Switch
              checked={values.fullscreen}
              disabled={playing}
              className="disabled:cursor-default"
              aria-label={i18n._(ROWS.fullscreen.name)}
              onCheckedChange={(on) => change({ fullscreen: on })}
            />
          }
        />
      </SettingsSection>
      <SettingsSection title={t`While playing`}>
        <SettingRow setting={ROWS.whilePlaying}>
          <Select
            value={values.whilePlaying}
            disabled={playing}
            onValueChange={(next) => change({ whilePlaying: next })}
          >
            <SelectTrigger
              size="sm"
              aria-label={i18n._(ROWS.whilePlaying.name)}
              className="w-52"
            >
              <SelectValue />
            </SelectTrigger>
            <SelectContent align="end">
              {WHILE_PLAYING.map(({ value, label }) => (
                <SelectItem key={value} value={value}>
                  {i18n._(label)}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </SettingRow>
        <SettingRow setting={ROWS.afterGame}>
          <Blocked
            reason={
              minimised
                ? null
                : t`Only when the launcher is minimized while playing`
            }
            wrapped
          >
            <Switch
              checked={values.backAfterGame}
              aria-label={i18n._(ROWS.afterGame.name)}
              onCheckedChange={(on) => change({ backAfterGame: on })}
            />
          </Blocked>
        </SettingRow>
      </SettingsSection>
    </>
  );
}
