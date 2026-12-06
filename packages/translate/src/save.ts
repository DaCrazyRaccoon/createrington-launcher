import { readPo, writtenPo, type Source } from "./catalogue";
import { faultsIn, isHalfWritten, typedOf, type Work } from "./work";

export interface PoFile {
  name: string;
  text: string;
  /** How many texts of the file are translated. */
  translated: number;
  /** How many of them the build does not have. */
  fresh: number;
  /** How many typed texts have a problem and are not in the file. */
  leftOut: number;
}

/** The `.po` file of the language with the work in it, laid out as the file of the build is. */
export async function fileOf(source: Source, work: Work): Promise<PoFile> {
  const file = await readPo(source.file, source.language);
  let fresh = 0;
  let leftOut = 0;
  for (const id of Object.keys(work)) {
    const entry = source.catalogue.get(id);
    const written = file[id];
    if (!entry || !written) continue;
    const text = typedOf(entry, work);
    if (text === entry.translation) continue;
    if (faultsIn(entry, work).length > 0) {
      leftOut += 1;
      continue;
    }
    if (isHalfWritten(entry, work)) continue;
    written.translation = text;
    if (entry.translation === "") fresh += 1;
  }
  const translated = Object.values(file).filter(
    (message) => !message.obsolete && message.translation,
  ).length;
  return {
    name: `${source.language}.po`,
    text: await writtenPo(file, source),
    translated,
    fresh,
    leftOut,
  };
}
