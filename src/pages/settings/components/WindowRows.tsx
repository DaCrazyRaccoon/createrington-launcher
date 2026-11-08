import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Switch,
} from "@createrington/ui";
import { RotateCcw } from "lucide-react";
import type {
  SettingsForm,
  SettingsValues,
} from "@/pages/settings/hooks/use-settings-form";
import { OverriddenRow } from "@/pages/settings/components/OverriddenRow";
import {
  GAMES_OWN_SIZE,
  isGamesOwnSize,
  parseSize,
  SIZE_HINT,
  SIZE_HINT_FULLSCREEN,
  sizeText,
  WHILE_PLAYING,
  type WhilePlaying,
} from "@/lib/gameWindow";
import type { Overrides } from "@/lib/settings";
import { SETTINGS } from "@/lib/settingsSearch";
import { WindowSizeFields } from "@/components/window-size-fields";
import { Hint } from "@/components/ui/hint";
import { IconButton } from "@/components/ui/icon-button";
import { SettingRow, SettingsSection } from "@/components/ui/setting-rows";

const ROWS = SETTINGS.game;
const ON = "On";
const OFF = "Off";
const ONLY_MINIMISED = "Only when the launcher is minimised while playing";

interface WindowRowsProps {
  form: SettingsForm;
  overrides: Overrides | null;
  playing: boolean;
  onOpenOptions: (instance: string) => void;
}

function SizeRow({ form, overrides, playing, onOpenOptions }: WindowRowsProps) {
  const { draft } = form;
  const values = draft.values;
  const refusal = draft.refusal;
  const problem =
    refusal?.field === "windowWidth" || refusal?.field === "windowHeight"
      ? refusal.message
      : null;
  if (!values) return null;
  const size = parseSize(values.windowWidth, values.windowHeight);
  const own = size === null || !isGamesOwnSize(size);

  return (
    <OverriddenRow
      setting={ROWS.windowSize}
      hint={problem ?? (values.fullscreen ? SIZE_HINT_FULLSCREEN : SIZE_HINT)}
      problem={problem !== null}
      owners={
        overrides?.windowSize.map(({ instance, size }) => ({
          instance,
          value: sizeText(size),
        })) ?? null
      }
      onOpenOptions={onOpenOptions}
    >
      <div className="flex items-center gap-2">
        <WindowSizeFields
          width={values.windowWidth}
          height={values.windowHeight}
          disabled={playing}
          problem={problem !== null}
          onChange={(side, value) =>
            draft.change({
              windowWidth: side === "width" ? value : values.windowWidth,
              windowHeight: side === "height" ? value : values.windowHeight,
            })
          }
        />
        <Hint text="Reset" side="top">
          <IconButton
            label="Reset"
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

export function WindowRows(props: WindowRowsProps) {
  const { form, overrides, playing, onOpenOptions } = props;
  const { draft } = form;
  const values = draft.values;
  if (!values) return null;
  const change = (patch: Partial<SettingsValues>) => draft.change(patch);
  const minimised = values.whilePlaying === "minimised";

  return (
    <>
      <SettingsSection title="Window">
        <SizeRow {...props} />
        <OverriddenRow
          setting={ROWS.fullscreen}
          owners={
            overrides?.fullscreen.map(({ instance, on }) => ({
              instance,
              value: on ? ON : OFF,
            })) ?? null
          }
          onOpenOptions={onOpenOptions}
          control={
            <Switch
              checked={values.fullscreen}
              disabled={playing}
              className="disabled:cursor-default"
              aria-label={ROWS.fullscreen.name}
              onCheckedChange={(on) => change({ fullscreen: on })}
            />
          }
        />
      </SettingsSection>
      <SettingsSection title="While playing">
        <SettingRow setting={ROWS.whilePlaying}>
          <Select
            value={values.whilePlaying}
            disabled={playing}
            onValueChange={(next) =>
              change({ whilePlaying: next as WhilePlaying })
            }
          >
            <SelectTrigger
              size="sm"
              aria-label={ROWS.whilePlaying.name}
              className="w-52"
            >
              <SelectValue />
            </SelectTrigger>
            <SelectContent align="end">
              {WHILE_PLAYING.map(({ value, label }) => (
                <SelectItem key={value} value={value}>
                  {label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </SettingRow>
        <SettingRow setting={ROWS.afterGame}>
          <Hint text={ONLY_MINIMISED} side="top" when={() => !minimised}>
            <span className="inline-flex">
              <Switch
                checked={values.backAfterGame}
                aria-disabled={!minimised || undefined}
                className="aria-disabled:cursor-not-allowed aria-disabled:opacity-50"
                aria-label={ROWS.afterGame.name}
                onCheckedChange={(on) => {
                  if (minimised) change({ backAfterGame: on });
                }}
              />
            </span>
          </Hint>
        </SettingRow>
      </SettingsSection>
    </>
  );
}
