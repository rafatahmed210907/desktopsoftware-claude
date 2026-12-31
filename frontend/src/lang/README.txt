frontend/src/lang/
==================

The languages of the app. The English text in the source is the key, so English
needs no file, and only the chosen language is loaded.

say.ts        The lookup: texts, plurals, texts of the backend (told), names within a
              sentence (within), numbers and dates.
choice.ts     Which language was chosen, and changing it.
languages.ts  The languages, each with its own words for the first start.
fr.json ...   The translations, one file for each language.
texts.json    The texts of each source file. Made by "npm run texts"; don't edit it.
backend.json  Texts that come from Rust.
same.json     Names that are the same in every language.

A new text: write it in English in the source, run "npm run texts", and add it to
each language. lang.test.ts names what is missing and checks the placeholders.
