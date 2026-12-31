frontend/lang/
==============

Build tools for the languages of the app.

texts.mjs    Plugin for Vite and Vitest: puts the lookup around the texts that
             src/lang/texts.json lists for a file.
collect.mjs  "npm run texts": finds the texts in the source with the type checker of
             TypeScript and writes that list. Values in code, class names and names of
             keys are left out.
