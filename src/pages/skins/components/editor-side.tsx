import { i18n } from "@lingui/core";
import { t } from "@lingui/core/macro";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { cn } from "@createrington/ui";
import { ArrowLeftRight } from "lucide-react";
import { EDITOR_KEYS, swapLabel } from "@/lib/skin-model/editor-keys";
import { shownColours, typedColour } from "@/lib/skin-model/paint";
import { layerChoices } from "@/lib/skin-model/paint-labels";
import { Hint } from "@/components/ui/hint";
import { IconButton } from "@/components/ui/icon-button";
import { ArmsToggle } from "@/pages/skins/components/arms-toggle";
import { Choice } from "@/pages/skins/components/choice";
import type { SkinEditorState } from "@/pages/skins/hooks/use-skin-editor";

const ROWS_WIDTH = { maxWidth: "28rem" };
const SWATCH =
  "border-border focus-ring aria-pressed:ring-foreground rounded-sm border outline-none aria-pressed:ring-2";

interface EditorSideProps {
  editor: SkinEditorState;
  children: ReactNode;
}

interface SwatchesProps {
  label: string;
  colours: string[];
  picked: string;
  className: string;
  size: string;
  onPick: (colour: string) => void;
}

function Swatches({
  label,
  colours,
  picked,
  className,
  size,
  onPick,
}: SwatchesProps) {
  return (
    <div role="group" aria-label={label} className={className}>
      {colours.map((colour) => (
        <button
          key={colour}
          type="button"
          aria-label={t`Color ${colour}`}
          aria-pressed={colour === picked}
          className={cn(SWATCH, size)}
          style={{ backgroundColor: colour }}
          onClick={() => onPick(colour)}
        />
      ))}
    </div>
  );
}

function SkinColours({ editor }: { editor: SkinEditorState }) {
  const box = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);

  useEffect(() => {
    const measured = box.current;
    if (!measured) return;
    const measure = () => setWidth(measured.clientWidth);
    measure();
    const resized = new ResizeObserver(measure);
    resized.observe(measured);
    return () => resized.disconnect();
  }, []);

  return (
    <div ref={box}>
      <Swatches
        label={t`Palette`}
        colours={shownColours(editor.swatches, width)}
        picked={editor.colour}
        className="grid h-13 grid-cols-[repeat(auto-fill,1.5rem)] gap-1 overflow-hidden"
        size="h-6"
        onPick={editor.setColour}
      />
    </div>
  );
}

function ColourCode({ editor }: { editor: SkinEditorState }) {
  const [typed, setTyped] = useState<string | null>(null);

  function taken() {
    const colour = typed === null ? null : typedColour(typed);
    if (colour) editor.setColour(colour);
    setTyped(null);
  }

  return (
    <input
      type="text"
      aria-label={t`Color code`}
      value={typed ?? editor.colour}
      maxLength={7}
      spellCheck={false}
      autoComplete="off"
      className="text-muted-foreground focus:text-foreground focus-ring -mx-1.5 w-20 shrink-0 rounded-md bg-transparent px-1.5 py-0.5 font-mono text-[12.5px] outline-none hover:bg-hover focus:bg-hover"
      onChange={(event) => setTyped(event.target.value)}
      onBlur={taken}
      onKeyDown={(event) => {
        if (event.key === "Enter") event.currentTarget.blur();
        if (event.key !== "Escape") return;
        event.stopPropagation();
        setTyped(null);
      }}
    />
  );
}

export function EditorSide({ editor, children }: EditorSideProps) {
  return (
    <div className="border-border flex w-[clamp(15rem,calc(100cqw-3rem-100cqh),40rem)] shrink-0 flex-col border-l">
      <div className="border-border relative flex min-h-0 flex-1 flex-col border-b">
        {children}
        <Hint
          text={swapLabel(editor.stage)}
          keys={EDITOR_KEYS.swap.keys}
          side="left"
        >
          <IconButton
            label={i18n._(EDITOR_KEYS.swap.label)}
            className="border-border bg-background absolute top-2 right-2 size-7 border"
            onClick={editor.swap}
          >
            <ArrowLeftRight />
          </IconButton>
        </Hint>
      </div>
      <div
        className="flex shrink-0 flex-col gap-3 px-4 pt-3.5 pb-4"
        style={ROWS_WIDTH}
      >
        <ArmsToggle variant={editor.variant} onChange={editor.setVariant} />
        <div className="flex items-center justify-between gap-3 text-[13px]">
          {t`Layer`}
          <Choice
            label={t`Layer`}
            options={layerChoices()}
            value={editor.layer}
            className="w-52 grid-cols-3"
            onChange={editor.setLayer}
          />
        </div>
        <div className="flex items-center gap-2.5">
          <span
            className="border-input relative size-8 shrink-0 overflow-hidden rounded-md border"
            style={{ backgroundColor: editor.colour }}
          >
            <input
              type="color"
              aria-label={t`Color`}
              value={editor.colour}
              className="absolute inset-0 size-full cursor-pointer opacity-0"
              onChange={(event) => editor.setColour(event.target.value)}
            />
          </span>
          <ColourCode editor={editor} />
          <Swatches
            label={t`Recent colors`}
            colours={editor.recent}
            picked={editor.colour}
            className="flex min-w-0 gap-1"
            size="size-5 shrink-0"
            onPick={editor.setColour}
          />
        </div>
        <SkinColours editor={editor} />
      </div>
    </div>
  );
}
