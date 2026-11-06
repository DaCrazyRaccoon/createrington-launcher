import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Switch,
} from "@createrington/ui";
import type {
  SettingsForm,
  SettingsValues,
} from "@/pages/settings/hooks/use-settings-form";
import { OwnValues } from "@/pages/settings/components/OwnValues";
import {
  GAMES_OWN_SIZE,
  sizeText,
  WHILE_PLAYING,
  type WhilePlaying,
} from "@/lib/gameWindow";
import type { Overrides } from "@/lib/settings";
import { SETTINGS } from "@/lib/settingsSearch";
import { useRevealFocus } from "@/hooks/use-reveal-focus";
import { WindowSizeFields } from "@/components/window-size-fields";
import {
  SettingBlock,
  SettingRow,
  SettingsSection,
  SettingText,
} from "@/components/ui/setting-rows";

const ROWS = SETTINGS.game;
const ON = "On";
const OFF = "Off";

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
  const shown = values?.windowSizeOn === true;
  const [width, reveal] = useRevealFocus(shown);
  if (!values) return null;

  const turn = (on: boolean) => {
    reveal(on);
    const filled =
      on && values.windowWidth === "" && values.windowHeight === ""
        ? {
            windowWidth: String(GAMES_OWN_SIZE.width),
            windowHeight: String(GAMES_OWN_SIZE.height),
          }
        : {};
    draft.change({ windowSizeOn: on, ...filled });
  };

  return (
    <SettingBlock setting={ROWS.windowSize} className="flex flex-col gap-2">
      <div className="flex min-h-9 items-center justify-between gap-4">
        <div>
          <SettingText
            setting={ROWS.windowSize}
            hint={problem ?? undefined}
            problem={problem !== null}
          />
          <OwnValues
            name={ROWS.windowSize.name}
            owners={
              overrides?.windowSize.map(({ instance, size }) => ({
                instance,
                value: sizeText(size),
              })) ?? null
            }
            onOpen={onOpenOptions}
          />
        </div>
        <Switch
          checked={shown}
          disabled={playing}
          className="disabled:cursor-default"
          aria-label={`${ROWS.windowSize.name} on`}
          onCheckedChange={turn}
        />
      </div>
      <WindowSizeFields
        width={values.windowWidth}
        height={values.windowHeight}
        disabled={playing || !shown}
        problem={problem !== null}
        widthRef={width}
        onChange={(side, value) =>
          draft.change({
            windowWidth: side === "width" ? value : values.windowWidth,
            windowHeight: side === "height" ? value : values.windowHeight,
          })
        }
      />
    </SettingBlock>
  );
}

export function WindowRows(props: WindowRowsProps) {
  const { form, overrides, playing, onOpenOptions } = props;
  const { draft } = form;
  const values = draft.values;
  if (!values) return null;
  const change = (patch: Partial<SettingsValues>) => draft.change(patch);

  return (
    <>
      <SettingsSection title="Window">
        <SizeRow {...props} />
        <SettingBlock
          setting={ROWS.fullscreen}
          className="flex min-h-9 items-center justify-between gap-4"
        >
          <div>
            <SettingText setting={ROWS.fullscreen} />
            <OwnValues
              name={ROWS.fullscreen.name}
              owners={
                overrides?.fullscreen.map(({ instance, on }) => ({
                  instance,
                  value: on ? ON : OFF,
                })) ?? null
              }
              onOpen={onOpenOptions}
            />
          </div>
          <Switch
            checked={values.fullscreen}
            disabled={playing}
            className="disabled:cursor-default"
            aria-label={ROWS.fullscreen.name}
            onCheckedChange={(on) => change({ fullscreen: on })}
          />
        </SettingBlock>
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
          <Switch
            checked={values.backAfterGame}
            disabled={values.whilePlaying !== "minimised"}
            className="disabled:cursor-default"
            aria-label={ROWS.afterGame.name}
            onCheckedChange={(on) => change({ backAfterGame: on })}
          />
        </SettingRow>
      </SettingsSection>
    </>
  );
}
