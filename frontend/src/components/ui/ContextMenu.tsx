import { ChevronRight } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { cn } from '../../lib/cn';
import { popover } from '../../lib/motion';
import { Portal } from './Portal';

import { isEnabled, nextEnabledIndex } from './menu';
import type { MenuEntry, MenuPosition } from './menu';

const MARGIN = 6;

function MenuList({
  entries,
  position,
  onClose,
  onCloseAll,
  label,
  autoFocus,
  isSubmenu,
}: {
  entries: MenuEntry[];
  position: MenuPosition;
  onClose: () => void;
  onCloseAll: () => void;
  label: string;
  autoFocus: boolean;
  isSubmenu: boolean;
}) {
  const listRef = useRef<HTMLDivElement>(null);
  const [active, setActive] = useState(() => (autoFocus ? nextEnabledIndex(entries, -1, 1) : -1));
  const [openSub, setOpenSub] = useState<{ index: number; position: MenuPosition; focus: boolean } | null>(null);
  const hoverTimer = useRef<number | undefined>(undefined);
  const typeahead = useRef({ text: '', at: 0 });

  // Clamp inside the window: flip left/up when the menu would overflow.
  useLayoutEffect(() => {
    const list = listRef.current;
    if (!list) return;
    const rect = list.getBoundingClientRect();
    let { x, y } = position;
    if (x + rect.width > window.innerWidth - MARGIN) {
      x = isSubmenu && position.flipX !== undefined ? position.flipX - rect.width : window.innerWidth - rect.width - MARGIN;
    }
    if (y + rect.height > window.innerHeight - MARGIN) y = Math.max(MARGIN, window.innerHeight - rect.height - MARGIN);
    list.style.left = `${Math.max(MARGIN, x)}px`;
    list.style.top = `${Math.max(MARGIN, y)}px`;
    if (autoFocus) list.focus();
  }, [position, autoFocus, isSubmenu]);

  useEffect(() => () => window.clearTimeout(hoverTimer.current), []);

  const openSubmenuAt = useCallback(
    (index: number, focus: boolean) => {
      const row = listRef.current?.querySelector<HTMLElement>(`[data-index="${index}"]`);
      if (!row) return;
      const rect = row.getBoundingClientRect();
      setOpenSub({ index, position: { x: rect.right - 4, y: rect.top - 5, flipX: rect.left + 4 }, focus });
    },
    [],
  );

  const activate = (index: number) => {
    const entry = entries[index];
    if (!isEnabled(entry)) return;
    if (entry.submenu) {
      openSubmenuAt(index, true);
      return;
    }
    onCloseAll();
    entry.onSelect?.();
  };

  const onKeyDown = (event: React.KeyboardEvent) => {
    // Keys belong to the deepest open menu only.
    if (event.target !== listRef.current) return;
    switch (event.key) {
      case 'ArrowDown':
        event.preventDefault();
        setActive((index) => nextEnabledIndex(entries, index, 1));
        break;
      case 'ArrowUp':
        event.preventDefault();
        setActive((index) => nextEnabledIndex(entries, index < 0 ? entries.length : index, -1));
        break;
      case 'Home':
        event.preventDefault();
        setActive(nextEnabledIndex(entries, -1, 1));
        break;
      case 'End':
        event.preventDefault();
        setActive(nextEnabledIndex(entries, entries.length, -1));
        break;
      case 'Enter':
      case ' ':
        event.preventDefault();
        if (active >= 0) activate(active);
        break;
      case 'ArrowRight': {
        event.preventDefault();
        const entry = entries[active];
        if (isEnabled(entry) && entry.submenu) openSubmenuAt(active, true);
        break;
      }
      case 'ArrowLeft':
        if (isSubmenu) {
          event.preventDefault();
          onClose();
        }
        break;
      case 'Escape':
        event.preventDefault();
        event.stopPropagation();
        if (isSubmenu) onClose();
        else onCloseAll();
        break;
      case 'Tab':
        event.preventDefault();
        onCloseAll();
        break;
      default: {
        // Type-ahead: jump to the next item starting with the typed letters.
        if (event.key.length !== 1 || event.ctrlKey || event.altKey || event.metaKey) return;
        const now = performance.now();
        typeahead.current.text = now - typeahead.current.at > 600 ? event.key.toLowerCase() : typeahead.current.text + event.key.toLowerCase();
        typeahead.current.at = now;
        const start = Math.max(active, 0);
        for (let offset = 0; offset < entries.length; offset += 1) {
          const index = (start + offset + (typeahead.current.text.length === 1 ? 1 : 0)) % entries.length;
          const entry = entries[index];
          if (isEnabled(entry) && entry.label.toLowerCase().startsWith(typeahead.current.text)) {
            setActive(index);
            break;
          }
        }
      }
    }
  };

  const activeId = active >= 0 ? `${label}-${entries[active]?.id ?? ''}` : undefined;

  return (
    <>
      <motion.div
        ref={listRef}
        role="menu"
        aria-label={label}
        aria-activedescendant={activeId}
        tabIndex={-1}
        variants={popover}
        initial="hidden"
        animate="show"
        exit="exit"
        onKeyDown={onKeyDown}
        onContextMenu={(event) => event.preventDefault()}
        className="glass-raised fixed z-[70] min-w-[232px] max-w-[320px] p-[5px] outline-none"
        style={{ left: -9999, top: -9999, borderRadius: 'var(--r-md)', transformOrigin: 'top left' }}
      >
        {entries.map((entry, index) => {
          if (entry.kind === 'separator') {
            return <div key={entry.id} role="separator" className="mx-2 my-[5px] h-px" style={{ background: 'var(--border)' }} />;
          }
          if (entry.kind === 'label') {
            return (
              <div key={entry.id} className="label-caps px-3 pb-1 pt-2" role="presentation">
                {entry.label}
              </div>
            );
          }
          const Icon = entry.icon;
          const selected = index === active;
          return (
            <div
              key={entry.id}
              id={`${label}-${entry.id}`}
              data-index={index}
              role="menuitem"
              aria-disabled={entry.disabled || undefined}
              aria-haspopup={entry.submenu ? 'menu' : undefined}
              aria-expanded={entry.submenu ? openSub?.index === index : undefined}
              onMouseEnter={() => {
                if (entry.disabled) return;
                setActive(index);
                window.clearTimeout(hoverTimer.current);
                hoverTimer.current = window.setTimeout(() => {
                  if (entry.submenu) openSubmenuAt(index, false);
                  else setOpenSub(null);
                }, 140);
              }}
              onClick={() => activate(index)}
              className={cn(
                'relative flex h-8 cursor-default items-center gap-3 rounded-[8px] px-3 text-[12.5px]',
                entry.disabled ? 'opacity-40' : entry.danger ? 'text-bad' : 'text-text',
              )}
            >
              {selected && !entry.disabled && (
                <motion.span
                  layoutId={`menu-highlight-${label}`}
                  className="absolute inset-0 rounded-[8px]"
                  style={{ background: entry.danger ? 'rgb(var(--bad-rgb) / 0.12)' : 'var(--hover)' }}
                  transition={{ type: 'spring', stiffness: 700, damping: 45 }}
                  aria-hidden
                />
              )}
              <span className="relative grid w-4 shrink-0 place-items-center text-muted">
                {Icon && <Icon size={15} className={entry.danger ? 'text-bad' : ''} aria-hidden />}
              </span>
              <span className="relative min-w-0 flex-1 truncate">{entry.label}</span>
              {entry.shortcut && <span className="relative text-[11px] text-faint">{entry.shortcut}</span>}
              {entry.submenu && <ChevronRight size={14} className="relative text-faint" aria-hidden />}
            </div>
          );
        })}
      </motion.div>
      <AnimatePresence>
        {openSub && (() => {
          const parent = entries[openSub.index];
          if (!isEnabled(parent) || !parent.submenu) return null;
          return (
            <MenuList
              key={parent.id}
              entries={parent.submenu}
              position={openSub.position}
              label={`${label}-${parent.id}`}
              autoFocus={openSub.focus}
              isSubmenu
              onClose={() => {
                setOpenSub(null);
                listRef.current?.focus();
              }}
              onCloseAll={onCloseAll}
            />
          );
        })()}
      </AnimatePresence>
    </>
  );
}

export interface ContextMenuProps {
  /** Where to open (client coordinates), or null when closed. */
  position: MenuPosition | null;
  entries: MenuEntry[];
  onClose: () => void;
  label?: string;
}

/**
 * Windows 11-style glass context menu: icons, shortcuts, separators,
 * submenus, danger items, full keyboard support (arrows, Home/End,
 * type-ahead, Enter, Escape, Left/Right for submenus). Closes on outside
 * press, scroll, resize and window blur.
 */
export function ContextMenu({ position, entries, onClose, label = 'Context menu' }: ContextMenuProps) {
  const rootRef = useRef<HTMLDivElement>(null);
  const restoreFocus = useRef<HTMLElement | null>(null);

  useEffect(() => {
    if (!position) return;
    restoreFocus.current = document.activeElement as HTMLElement | null;
    const onPointer = (event: PointerEvent) => {
      if (rootRef.current?.contains(event.target as Node)) return;
      onClose();
    };
    const onScroll = (event: Event) => {
      if (rootRef.current?.contains(event.target as Node)) return;
      onClose();
    };
    window.addEventListener('pointerdown', onPointer, true);
    window.addEventListener('scroll', onScroll, true);
    window.addEventListener('resize', onClose);
    window.addEventListener('blur', onClose);
    return () => {
      window.removeEventListener('pointerdown', onPointer, true);
      window.removeEventListener('scroll', onScroll, true);
      window.removeEventListener('resize', onClose);
      window.removeEventListener('blur', onClose);
      restoreFocus.current?.focus?.();
    };
  }, [position, onClose]);

  return (
    <Portal>
      <div ref={rootRef}>
        <AnimatePresence>
          {position && (
            <MenuList
              key={`${position.x}:${position.y}`}
              entries={entries}
              position={position}
              label={label}
              autoFocus
              isSubmenu={false}
              onClose={onClose}
              onCloseAll={onClose}
            />
          )}
        </AnimatePresence>
      </div>
    </Portal>
  );
}
