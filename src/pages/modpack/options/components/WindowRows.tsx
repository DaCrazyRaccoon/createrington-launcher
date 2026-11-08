import { Switch } from "@createrington/ui";
import type { OptionsForm } from "@/pages/modpack/options/hooks/use-options-form";
import { OverrideRow } from "@/pages/modpack/options/components/OverrideRow";
import {
  GAMES_OWN_SIZE,
  SIZE_HINT,
  SIZE_HINT_FULLSCREEN,
  sizeFields,
  type GameWindowSettings,
} from "@/lib/gameWindow";
import { useRevealFocus } from "@/hooks/use-reveal-focus";
import { WindowSizeFields } from "@/components/window-size-fields";

const SIZE_NAME = "Window size";
const FULLSCREEN_NAME = "Fullscreen";

interface WindowRowsProps {
  settings: GameWindowSettings;
  form: OptionsForm;
  disabled: boolean;
}

function SizeRow({ settings, form, disabled }: WindowRowsProps) {
  const { draft } = form;
  const own = draft.values?.windowOwn === true;
  const [width, reveal] = useRevealFocus(own);
  const refusal = draft.refusal;
  const problem =
    refusal?.field === "windowWidth" || refusal?.field === "windowHeight"
      ? refusal.message
      : null;
  const launcher = sizeFields(settings.launcherSize ?? GAMES_OWN_SIZE);
  const values = draft.values;
  const fullscreen =
    values?.fullscreenOwn === true
      ? values.fullscreen
      : settings.launcherFullscreen;

  return (
    <OverrideRow
      name={SIZE_NAME}
      hint={problem ?? (fullscreen ? SIZE_HINT_FULLSCREEN : SIZE_HINT)}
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
          draft.change({
            windowWidth: side === "width" ? value : (values?.windowWidth ?? ""),
            windowHeight:
              side === "height" ? value : (values?.windowHeight ?? ""),
          })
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
        name={FULLSCREEN_NAME}
        hint="Start the game in fullscreen"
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
          aria-label={FULLSCREEN_NAME}
          onCheckedChange={(on) => draft.change({ fullscreen: on })}
        />
      </OverrideRow>
    </>
  );
}
