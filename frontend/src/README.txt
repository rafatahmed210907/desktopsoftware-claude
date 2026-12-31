frontend/src/
==============

App.tsx        Root layout: boot loader, title bar, sidebar, views.
main.tsx       React entry point.
components/    Small feature folders (dashboard, sidebar, settings, ...).
stores/        Zustand state (UI view, settings mirror).
lib/           bridge.ts (typed IPC), cn.ts (class names).
lang/          The languages: their texts, and the lookup.
types/         Shared TypeScript models.
styles/        Tailwind entry, theme tokens, base and animations.
test/          Vitest setup.
