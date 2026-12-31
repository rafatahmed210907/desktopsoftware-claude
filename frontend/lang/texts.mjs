// Finds the texts a person sees, and puts the lookup around them when the app
// is built. The code keeps its plain English; `src/lang/texts.json` lists what
// is a text in which file (`npm run texts` writes it, a test keeps it right).
import ts from 'typescript';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

const WORDS = /\p{L}{2}/u;
/** Attributes and properties that are never read by a person. */
const CODE_PROPS = /^(className|class|id|key|ref|type|role|variant|size|tone|href|src|d|fill|stroke\w*|viewBox|style|name|layoutId|icon|align|as|side|kind|view|words|keywords|option|command|event|code|transform|background\w*|color|colour|border\w*|box\w*|font\w*|gridTemplate\w*|grid\w*|filter|transition|cursor|overflow|position|display|width|height|inset|margin\w*|padding\w*|preserveAspectRatio|dateStyle|timeStyle|month|day|weekday|hour|minute|year|autoComplete|mode|status|url|repo|link|licence|license|author|version|path|file|exe)$/;
/** Calls whose texts are names for the program itself. */
const CODE_CALLS = /(^|\.)(invoke|cn|clsx|getItem|setItem|removeItem|querySelector(All)?|addEventListener|removeEventListener|matchMedia|setProperty|setAttribute|getAttribute|startsWith|endsWith|includes|indexOf|split|has|closest|createElement|onBackendEvent|listen|warn|error|log|info|debug|getElementById|getPropertyValue|test|match|search|getContext|RegExp|fetch|openPath|openExternal|createJSONStorage|useSteadyOrder|codes|option|stagedValue|NumberFormat|DateTimeFormat|Set|Map)$/;
const CLASSES = /^(top|bottom|left|right|center)( (top|bottom|left|right|center))?$|\w+:grid-cols|^(blur|inset|min|max|button:not)\(|^\{\d\}-title$|^(rename-error|search-\S+)$|\w+:col-span|(^|\s)(flex|grid|absolute|relative|block|inline(-\w+)?|(m|p)[xytblr]?-\S+|text-\S+|w-\S+|h-\S+|bg-\S+|border(-\S+)?|rounded\S*|shrink-0|min-w-\S+|gap-\S+|col-span-\S+)(\s|$)|var\(--|^\s*(rgba?|calc|linear-gradient|radial-gradient|translate\w*|scale|M\d|url)\b|%\s*\{\d\}%|^\{?\d*\}?(px|%|deg|ms|s)?$/;

export function files(root) {
  const out = [];
  const walk = (dir) => {
    for (const entry of readdirSync(join(root, dir), { withFileTypes: true })) {
      const path = `${dir}/${entry.name}`;
      if (entry.isDirectory()) walk(path);
      else if (/\.tsx?$/.test(path) && !/\.test\.|\.d\.ts$|\/test\/|[mM]ock|lib\/bridge\.ts|src\/lang\/|src\/main\.tsx|data\/(changelog|changePlaces|highlights)\.ts|lib\/(changelog|events|edition|useMasonry)\.ts|overlay\/keys\.ts/.test(path)) out.push(path);
    }
  };
  walk('src');
  return out.sort();
}

export const parse = (path, code) => ts.createSourceFile(path, code, ts.ScriptTarget.Latest, true, path.endsWith('x') ? ts.ScriptKind.TSX : ts.ScriptKind.TS);

/** What JSX makes of the text between two tags. */
function jsxText(raw) {
  const lines = raw.replace(/\r/g, '').split('\n');
  return lines
    .map((line, i) => {
      let text = line.replace(/\t/g, ' ');
      if (i > 0) text = text.replace(/^ +/, '');
      if (i < lines.length - 1) text = text.replace(/ +$/, '');
      return text;
    })
    .filter(Boolean)
    .join(' ')
    .replace(/&nbsp;/g, '\u00a0').replace(/&amp;/g, '&').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&apos;|&rsquo;/g, (m) => (m === '&apos;' ? "'" : '’')).replace(/&hellip;/g, '…').replace(/&middot;/g, '·');
}

const literal = (node) => node && (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node));
const bare = (node) => (node && ts.isParenthesizedExpression(node) ? bare(node.expression) : node);

/** `n === 1 ? '' : 's'`: one text for one, another for more. */
function plural(node) {
  const it = bare(node);
  if (!it || !ts.isConditionalExpression(it) || !ts.isBinaryExpression(it.condition) || !literal(it.whenTrue) || !literal(it.whenFalse)) return null;
  const { left, right, operatorToken } = it.condition;
  if (!ts.isNumericLiteral(right) || right.text !== '1') return null;
  if (operatorToken.kind === ts.SyntaxKind.EqualsEqualsEqualsToken) return { count: left, one: it.whenTrue.text, other: it.whenFalse.text };
  if (operatorToken.kind === ts.SyntaxKind.ExclamationEqualsEqualsToken || operatorToken.kind === ts.SyntaxKind.GreaterThanToken) return { count: left, one: it.whenFalse.text, other: it.whenTrue.text };
  return null;
}

const escape = (text) => text.replace(/\{(\d+)\}/g, '{ $1}');

/** A message out of texts and values: `{ keys: [one, other?], count, values }`. */
function message(parts) {
  const values = [];
  let [one, other, count, many] = ['', '', null, false];
  for (const part of parts) {
    if (typeof part === 'string') { one += escape(part); other += escape(part); continue; }
    const forms = plural(part);
    if (forms) {
      if (count && count.getText() !== forms.count.getText()) many = true;
      count = forms.count;
      one += forms.one;
      other += forms.other;
      continue;
    }
    if (literal(bare(part))) { one += bare(part).text; other += bare(part).text; continue; }
    const at = `{${values.push(part) - 1}}`;
    one += at;
    other += at;
  }
  return { keys: count ? [one, other] : [one], count, values, many };
}

const worded = (keys) => keys.some((key) => WORDS.test(key.replace(/\{\d+\}/g, '')));
const element = (node) => ts.isJsxElement(node) || ts.isJsxSelfClosingElement(node) || ts.isJsxFragment(node);
const makesElement = (node) => {
  let found = false;
  const look = (n) => { if (element(n)) found = true; else if (!found && !ts.isFunctionLike(n)) ts.forEachChild(n, look); };
  look(node);
  return found;
};

function nameOfCall(node) {
  return (ts.isCallExpression(node) || ts.isNewExpression(node)) ? node.expression.getText() : '';
}

/** A `name` is for people where something says what it does, or which keys it has. */
const isName = (property) => property.name.getText() === 'name' && property.parent.properties?.some((other) => /^(what|keys)$/.test(other.name?.getText() ?? ''));

/** Whether this string stands where only the program reads it. */
function forTheProgram(node) {
  const p = node.parent;
  if (ts.isImportDeclaration(p) || ts.isExportDeclaration(p) || ts.isLiteralTypeNode(p) || ts.isExternalModuleReference(p)) return true;
  if ((ts.isPropertyAssignment(p) || ts.isPropertySignature(p) || ts.isMethodDeclaration(p) || ts.isBindingElement(p)) && p.name === node) return true;
  if (ts.isElementAccessExpression(p) || ts.isCaseClause(p) || ts.isTaggedTemplateExpression(p) || ts.isEnumMember(p) || ts.isComputedPropertyName(p)) return true;
  if (ts.isBinaryExpression(p) && /^(===|!==|==|!=|in|<|>)$/.test(p.operatorToken.getText())) return true;
  for (let at = node, up = node.parent; up; at = up, up = up.parent) {
    if ((ts.isCallExpression(up) || ts.isNewExpression(up)) && up.expression !== at) return CODE_CALLS.test(nameOfCall(up));
    if (ts.isPropertyAssignment(up)) return !isName(up) && CODE_PROPS.test(up.name.getText().replace(/['"]/g, ''));
    if (ts.isJsxAttribute(up)) return CODE_PROPS.test(up.name.getText());
    if (ts.isJsxExpression(up) && !ts.isJsxAttribute(up.parent)) return false;
    if (ts.isFunctionLike(up) || ts.isStatement(up)) return false;
  }
  return false;
}

/** In JSX, or in an attribute with words: there also a small word alone is a text. */
function shown(node) {
  for (let up = node.parent; up; up = up.parent) {
    if (ts.isJsxAttribute(up)) return /^(title|label|hint|subtitle|description|eyebrow|placeholder|alt|detail|text|aria-\w+|\w+Label)$/.test(up.name.getText());
    if (ts.isJsxExpression(up) && !ts.isJsxAttribute(up.parent)) return true;
    if (ts.isPropertyAssignment(up)) return /^(title|label|hint|subtitle|description|text|detail)$/.test(up.name.getText());
    if (ts.isCallExpression(up) || ts.isFunctionLike(up) || ts.isStatement(up)) return false;
  }
  return false;
}

/** Is it one of a few fixed values, such as `'left' | 'right'`? */
function fixedValue(node, checker) {
  const type = checker.getContextualType(node);
  if (!type) return false;
  const one = (t) => (t.flags & (ts.TypeFlags.StringLiteral | ts.TypeFlags.TemplateLiteral | ts.TypeFlags.Index)) !== 0;
  const parts = type.isUnion() ? type.types : [type];
  return parts.some(one) && !parts.some((t) => t.flags & ts.TypeFlags.String);
}

/** Every text of a file. With `checker`, those the program uses itself are left out. */
export function spots(source, checker) {
  const out = [];
  const visit = (node) => {
    if (ts.isTypeNode(node) && !ts.isExpressionWithTypeArguments(node)) return;
    if (ts.isJsxElement(node) || ts.isJsxFragment(node)) children(node);
    if (ts.isTemplateExpression(node) && !/^`span /.test(node.getText())) {
      const parts = [node.head.text, ...node.templateSpans.flatMap((span) => [span.expression, span.literal.text])];
      const found = message(parts);
      if (worded(found.keys) && !CLASSES.test(found.keys[0]) && (/\s/.test(found.keys[0].trim()) || shown(node)) && !forTheProgram(node) && !(checker && fixedValue(node, checker))) {
        out.push({ kind: 'text', start: node.getStart(), end: node.end, ...found });
      }
    } else if (literal(node) && !ts.isJsxAttribute(node.parent)) {
      if (one(node)) out.push({ kind: 'text', start: node.getStart(), end: node.end, keys: [node.text], values: [], count: null });
    } else if (ts.isJsxAttribute(node) && node.initializer && ts.isStringLiteral(node.initializer) && (!CODE_PROPS.test(node.name.getText()) || (node.name.getText() === 'name' && /^\p{Lu}.* /u.test(node.initializer.text)))) {
      const text = jsxText(node.initializer.text);
      if (WORDS.test(text) && !(checker && fixedValue(node.initializer, checker)) && !CLASSES.test(text) && (/\s|^\p{Lu}/u.test(text) || shown(node.initializer) || /label|title|hint|text/i.test(node.name.getText()))) {
        out.push({ kind: 'attribute', start: node.initializer.getStart(), end: node.initializer.end, keys: [text], values: [], count: null });
      }
    }
    ts.forEachChild(node, visit);
  };
  const one = (node) => {
    const { text } = node;
    if (/prefers-color-scheme|\$1|^span /.test(text)) return false;
    // Of a key only its name is read, not its code or what is printed on it.
    if (source.fileName.endsWith('/keyboard/keys.ts') && ts.isArrayLiteralExpression(node.parent) && node.parent.elements.indexOf(node) !== 2) return false;
    // The words the search also finds a page by stay English; it finds the page by its name, too.
    if (source.fileName.endsWith('/places.ts') && /^[a-z.\d]/.test(text)) return false;
    if (!WORDS.test(text) || /^[A-Z0-9 +./-]+$/.test(text) || CLASSES.test(text) || forTheProgram(node)) return false;
    if (!/\s/.test(text.trim()) && !/^(\p{Lu}|\d+-)/u.test(text) && !shown(node) && !source.fileName.endsWith('/lib/time.ts')) return false;
    // The two halves of "file" and "files" belong to the text around them.
    if (ts.isConditionalExpression(node.parent) && plural(node.parent) && inMessage(node.parent)) return false;
    return !(checker && fixedValue(node, checker));
  };
  const inMessage = (node) => {
    const up = node.parent;
    if (ts.isTemplateSpan(up)) return true;
    return ts.isJsxExpression(up) && !ts.isJsxAttribute(up.parent) && up.parent.children?.some((child) => ts.isJsxText(child) && WORDS.test(child.text));
  };
  const children = (node) => {
    const list = node.children.filter((child) => !(ts.isJsxText(child) && jsxText(child.text) === '') && !(ts.isJsxExpression(child) && !child.expression));
    const said = (child) => (ts.isJsxText(child) && WORDS.test(jsxText(child.text)));
    if (!list.some(said)) return;
    let [from, to] = [0, list.length];
    // Pictures and whole blocks before and behind are not part of the sentence.
    const apart = (child) => (ts.isJsxText(child) ? !/\S/.test(jsxText(child.text)) : ts.isJsxExpression(child) ? makesElement(child.expression) : ts.isJsxSelfClosingElement(child) || (ts.isJsxElement(child) && /^(ul|ol|li|div|p|svg|Badge|Button|NewDot)$/.test(child.openingElement.tagName.getText())));
    while (from < to && apart(list[from])) from += 1;
    while (to > from && apart(list[to - 1])) to -= 1;
    const run = list.slice(from, to);
    const found = message(run.map((child) => (ts.isJsxText(child) ? jsxText(child.text) : ts.isJsxExpression(child) ? child.expression : child)));
    const lead = found.keys[0].match(/^\s*/)[0];
    const tail = found.keys[0].match(/\s*$/)[0];
    out.push({ kind: 'children', start: run[0].pos, end: run[run.length - 1].end, ...found, keys: found.keys.map((key) => key.trim()), lead, tail });
  };
  visit(source);
  return out;
}

/** The code with a lookup around each text that `known` lists. */
export function transform(path, code, known) {
  const source = parse(path, code);
  const wanted = new Set(known);
  const all = spots(source).filter((spot) => spot.keys.every((key) => wanted.has(key)));
  if (all.length === 0) return null;
  const inside = (start, end, own) => {
    let [out, at] = ['', start];
    // The outermost first; what lies in them is done with them.
    const here = all.filter((spot) => spot !== own && spot.start >= start && spot.end <= end).sort((a, b) => a.start - b.start || b.end - a.end);
    for (const spot of here) {
      if (spot.start < at) continue;
      out += code.slice(at, spot.start) + write(spot);
      at = spot.end;
    }
    return out + code.slice(at, end);
  };
  const write = (spot) => {
    const values = spot.values.map((value) => inside(value.getStart(), value.end, spot));
    const words = spot.keys.map((key) => JSON.stringify(key)).join(', ');
    const rest = values.length > 0 ? `, ${values.map((value) => `(${value})`).join(', ')}` : '';
    if (spot.kind === 'children') {
      const call = spot.count ? `__say.pluralNodes(${inside(spot.count.getStart(), spot.count.end, spot)}, ${words}${rest})` : values.length > 0 ? `__say.nodes(${words}${rest})` : `__say.text(${words})`;
      return `${spot.lead ? '{" "}' : ''}{${call}}${spot.tail ? '{" "}' : ''}`;
    }
    const call = spot.count ? `__say.plural(${inside(spot.count.getStart(), spot.count.end, spot)}, ${words}${rest})` : `__say.text(${words}${rest})`;
    return spot.kind === 'attribute' ? `{${call}}` : call;
  };
  return `import * as __say from '/src/lang/say.ts';\n${inside(0, code.length, null)}`;
}

/** For Vite and Vitest. */
export function texts(root) {
  const list = JSON.parse(readFileSync(join(root, 'src/lang/texts.json'), 'utf8'));
  return {
    name: 'texts',
    enforce: 'pre',
    transform(code, id) {
      const path = id.split('?')[0].replace(/\\/g, '/');
      const known = list[path.slice(path.lastIndexOf('/src/') + 1)];
      if (!known || path.includes('/node_modules/')) return null;
      const changed = transform(path, code, known);
      return changed && { code: changed, map: null };
    },
  };
}
