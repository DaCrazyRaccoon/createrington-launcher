import { Switch } from "@createrington/ui";
import { ArmsToggle } from "@/pages/skins/components/ArmsToggle";
import { SkinModel } from "@/pages/skins/components/SkinModel";
import type { SkinEditorState } from "@/pages/skins/hooks/use-skin-editor";

export function EditorSide({ editor }: { editor: SkinEditorState }) {
  return (
    <div className="border-border flex w-[clamp(15rem,calc(100cqw-3rem-100cqh),40rem)] shrink-0 flex-col border-l">
      <div className="border-border flex min-h-0 flex-1 flex-col border-b">
        <SkinModel
          sheet={editor.sheet}
          variant={editor.variant}
          label="The skin you are painting, shown from all sides"
          spinning={false}
          revision={editor.revision}
          outer={editor.outer}
          zoomable
        />
      </div>
      <div className="flex shrink-0 flex-col gap-3 px-4 pt-3.5 pb-4">
        <ArmsToggle variant={editor.variant} onChange={editor.setVariant} />
        <label className="flex items-center justify-between gap-3 text-[13px]">
          Outer layer
          <Switch
            checked={editor.outer}
            aria-label="Show the outer layer on the model"
            onCheckedChange={editor.toggleOuter}
          />
        </label>
        <div className="flex items-center gap-2.5">
          <input
            type="color"
            aria-label="Colour"
            value={editor.colour}
            className="border-input size-8 shrink-0 cursor-pointer rounded-md border bg-transparent p-0"
            onChange={(event) => editor.setColour(event.target.value)}
          />
          <code className="text-muted-foreground text-[12.5px]">
            {editor.colour}
          </code>
        </div>
        {editor.swatches.length > 0 && (
          <div
            role="group"
            aria-label="Colours of this skin"
            className="grid grid-cols-[repeat(auto-fill,1.5rem)] gap-1"
          >
            {editor.swatches.map((swatch) => (
              <button
                key={swatch}
                type="button"
                aria-label={`Colour ${swatch}`}
                aria-pressed={swatch === editor.colour}
                className="border-border focus-ring aria-pressed:ring-foreground aspect-square rounded-sm border outline-none aria-pressed:ring-2"
                style={{ backgroundColor: swatch }}
                onClick={() => editor.setColour(swatch)}
              />
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
