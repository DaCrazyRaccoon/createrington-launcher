import { i18n } from "@lingui/core";
import { Switch } from "@createrington/ui";
import type { OptionsForm } from "@/pages/modpack/options/hooks/use-options-form";
import { OverrideRow } from "@/pages/modpack/options/components/override-row";
import { problemOf } from "@/lib/draft";
import { sizePatchOf } from "@/lib/game-form";
import {
  GAMES_OWN_SIZE,
  sizeFields,
  sizeHintOf,
  type GameWindowSettings,
} from "@/lib/game-window";
import { GAME_SETTINGS } from "@/lib/game-settings";
import { useRevealFocus } from "@/hooks/use-reveal-focus";
import { WindowSizeFields } from "@/components/window-size-fields";

const ROWS = GAME_SETTINGS;

interface WindowRowsProps {
  settings: GameWindowSettings;
  form: OptionsForm;
  disabled: boolean;
}

function SizeRow({ settings, form, disabled }: WindowRowsProps) {
  const { draft } = form;
  const own = draft.values?.windowOwn === true;
  const [width, reveal] = useRevealFocus(own);
  const problem = problemOf(draft.refusal, "windowWidth");
  const launcher = sizeFields(settings.launcherSize ?? GAMES_OWN_SIZE);
  const values = draft.values;
  const fullscreen =
    values?.fullscreenOwn === true
      ? values.fullscreen
      : settings.launcherFullscreen;

  return (
    <OverrideRow
      name={i18n._(ROWS.windowSize.name)}
      hint={problem ?? sizeHintOf(fullscreen)}
      problem={problem !== null}
      own={own}
      disabled={disabled}
      onChoose={(next) => {
        reveal(next);
        if (!next || !values) {
          form.choose("window", false);
          return;
        }
        const start = settings.launcherSize ?? GAMES_OWN_SIZE;
        draft.change({
          windowOwn: true,
          windowWidth: values.windowWidth || String(start.width),
          windowHeight: values.windowHeight || String(start.height),
        });
      }}
    >
      <WindowSizeFields
        width={own ? (values?.windowWidth ?? "") : launcher.width}
        height={own ? (values?.windowHeight ?? "") : launcher.height}
        disabled={disabled || !own}
        problem={problem !== null}
        widthRef={width}
        onChange={(side, value) =>
          draft.change(sizePatchOf(values, side, value))
        }
      />
    </OverrideRow>
  );
}

export function WindowRows(props: WindowRowsProps) {
  const { settings, form, disabled } = props;
  const { draft } = form;
  const own = draft.values?.fullscreenOwn === true;

  return (
    <>
      <SizeRow {...props} />
      <OverrideRow
        name={i18n._(ROWS.fullscreen.name)}
        hint={i18n._(ROWS.fullscreen.hint)}
        own={own}
        disabled={disabled}
        onChoose={(next) => form.choose("fullscreen", next)}
      >
        <Switch
          checked={
            own
              ? draft.values?.fullscreen === true
              : settings.launcherFullscreen
          }
          disabled={disabled || !own}
          className="disabled:cursor-default"
          aria-label={i18n._(ROWS.fullscreen.name)}
          onCheckedChange={(on) => draft.change({ fullscreen: on })}
        />
      </OverrideRow>
    </>
  );
}
