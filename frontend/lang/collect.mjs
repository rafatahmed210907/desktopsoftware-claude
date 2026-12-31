// `npm run texts`: writes src/lang/texts.json, the list of all texts.
import ts from 'typescript';
import { readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { files, spots } from './texts.mjs';

export function collect(root) {
  const config = ts.parseJsonConfigFileContent(ts.readConfigFile(join(root, 'tsconfig.json'), ts.sys.readFile).config, ts.sys, root);
  const program = ts.createProgram(config.fileNames, config.options);
  const checker = program.getTypeChecker();
  const [out, notes] = [{}, []];
  for (const path of files(root)) {
    const source = program.getSourceFile(resolve(root, path).replace(/\\/g, '/'));
    if (!source) continue;
    const found = spots(source, checker);
    const keys = [...new Set(found.flatMap((spot) => spot.keys))].sort();
    if (keys.length > 0) out[path] = keys;
    for (const spot of found) if (spot.many) notes.push(`${path}: two counts in one text: ${spot.keys[0]}`);
    // Without the types more is found; a text that is both is looked up in both places.
    const places = (list) => new Set(list.map((spot) => `${spot.start}:${spot.end}`));
    const sure = places(found);
    for (const spot of spots(source)) if (!sure.has(`${spot.start}:${spot.end}`) && spot.keys.every((key) => keys.includes(key))) notes.push(`${path}: also a value of the program: ${spot.keys[0]}`);
  }
  return { out, notes };
}

if (process.argv[1] && resolve(process.argv[1]) === resolve(import.meta.filename)) {
  const root = resolve(import.meta.dirname, '..');
  const { out, notes } = collect(root);
  writeFileSync(join(root, 'src/lang/texts.json'), `${JSON.stringify(out, null, 1)}\n`);
  notes.forEach((note) => console.log(note));
  const all = new Set(Object.values(out).flat());
  console.log(`${Object.keys(out).length} files, ${all.size} texts, ${[...all].reduce((sum, text) => sum + text.split(/\s+/).length, 0)} words`);
}
