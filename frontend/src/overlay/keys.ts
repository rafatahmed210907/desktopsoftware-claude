const MODIFIER_CODES = new Set(['ControlLeft', 'ControlRight', 'AltLeft', 'AltRight', 'ShiftLeft', 'ShiftRight', 'MetaLeft', 'MetaRight']);

/**
 * Turns a key press into a shortcut string the shell can register
 * ("Ctrl+Shift+K", "Alt+Digit1", "F9"), or null while only modifiers are
 * held. Uses the physical key (event.code), so keyboard layouts don't matter.
 */
export function comboFromEvent(event: KeyboardEvent): string | null {
  if (MODIFIER_CODES.has(event.code) || !event.code) return null;
  const mods = [event.ctrlKey && 'Ctrl', event.altKey && 'Alt', event.shiftKey && 'Shift', event.metaKey && 'Super'].filter(Boolean);
  const key = /^Key[A-Z]$/.test(event.code) ? event.code.slice(3) : event.code;
  return [...mods, key].join('+');
}

/** "Ctrl+Shift+Digit1" -> "Ctrl + Shift + 1" for display. */
export function prettyHotkey(hotkey: string): string {
  return hotkey
    .split('+')
    .map((part) =>
      part
        .replace(/^Key([A-Z])$/, '$1')
        .replace(/^Digit(\d)$/, '$1')
        .replace(/^Numpad(\d)$/, 'Num $1')
        .replace(/^Arrow/, '')
        .replace(/^Control$/, 'Ctrl')
        .replace(/^Super$/, 'Win'),
    )
    .join(' + ');
}
